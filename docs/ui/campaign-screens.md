# The Race Campaign's two screens: `Grid Selection` and `Cell Selection`

**Status: both screens draw, off the disc's own `CellMode_Definition.xml` and
the real 236-cell campaign, and confirming a cell launches it.** The player
can page through all sixteen grid tiers, drill into a tier's own hex grid,
and see a selected cell's detail panel - track, class, laps, weapons,
points, medal, and (where the disc shows them) the three medal targets.
Confirming a cell in one of the six modes this engine implements
(`Race`/`Time Trial`/`Speed Lap`/`Zone`/`Elimination`/`Tournament`) opens
`Team Selection` and launches the cell's own race (a Tournament cell opens
its own first leg - see `docs/gameplay/race-modes.md#tournament`); a cell in
one of the three this engine does not (`Head2Head`/`Custom Grid`/`AI Race`)
logs why and stays on `Cell Selection`. See "Confirming a cell launches" below and
`docs/architecture/persistence.md` for the medal it earns and where it is
kept. **Both screens answer a mouse and a finger too, since 2026-09-14** -
hovering a tier tile or a hex selects it, a second click on the selection
confirms it, the paging arrows are clickable, and the secondary button (or
a click/tap while `Cell Help` is open) backs out - the same vocabulary
`docs/architecture/menus.md`'s "A mouse and a finger" already gives every
other front-end screen. See
[`oag_ui_screens::campaign::pointer`](../../crates/ui-screens/src/campaign/pointer.rs) for
the targets and the two-tap idiom, and its own module doc for why a hex is
hit-tested as a hexagon rather than its bounding box - the staggered grid's
neighbours overlap at their corners otherwise. Implemented in
[`oag_ui_screens::campaign`](../../crates/ui-screens/src/campaign.rs) (model, layout, draw),
[`oag_game::campaign`](../../crates/game/src/campaign.rs) (the shared read
off an open source), `crates/game/src/app/campaign_stage.rs` (what the
session holds open) and `crates/game/src/app/session/campaign.rs` (the
flow: `RACE CAMPAIGN` opens it, confirm and back move between the two
screens, and a confirmed cell launches). Captured headlessly with
`--menu-page grid-select` / `--menu-page cell-select`, on `pulse-psp-eu` -
the drawing alone; the launch itself was verified live under Xvfb with
`xdotool` driving the mouse on 2026-09-14 - hover, click, `Team Selection`,
an autopiloted race to its results table and back onto `Cell Selection` all
confirmed by screenshot (see the `campaign-pointer` lane's own report) -
not captured against the running original in this pass (see [Open](#open)).

This page is the *picture* half of
[`docs/formats/race-setup.md`](../formats/race-setup.md)'s "The Race
Campaign" section and
[`docs/ghidra/functions/psp-pulse-usa/race-campaign.md`](../ghidra/functions/psp-pulse-usa/race-campaign.md)'s
decompiled law: those pages read the XML and the executable, this one says
what this build draws and why. The frame around both screens - the tab, the
footer, the row colours - is [menus-original.md](menus-original.md)'s and is
not repeated. `docs/formats/race-campaign.md` and
`crates/tables/src/race_campaign.rs` are the parser this reads its 236 cells
through; nothing here re-derives that schema.

On a window taller than the grid the screens' header, footer prompts and ticker sit on the
window's edges and the hexes and detail panel stay put ([taller-windows.md](taller-windows.md)).

## What is authored, and where

`Data\Plugins\PI001\GUI\CellMode_Definition.xml` in `Data.wad`, dictionary-
shortened like every other Pulse front-end file. Two screens:
`<Screen type="GridSelection" name="Grid Selection">` and
`<Screen type="CellSelection" name="Cell Selection">`, both reachable from
`Main Menu`'s `FE_RACE_CAM` entry via `TournamentLoad` (a loading/autosave
dialog this build does not draw - see [Open](#open)).

## `Grid Selection`: sixteen tiers, four hexes at a time

**The `honey` counter's own formula settles the page shape without a
capture.** `GridSelection_Update` binds it to `"%d-%d / %d"` off
`index*4+1, index*4+4, max*4+4` - with sixteen grids that only closes if
`max` counts *pages* of four (`3*4+4 = 16`), not grids (`16*4+4 = 68`) or
tiers directly. So the `GridController name="Grid"` widget
(`MaxX="4" MaxY="1"`) is the current page's four tiers - a **row**, not a
flat wrapping list. `oag_ui_screens::campaign::GridSelection` implements it as one
flat `index` over every grid, `page()` and `slot()` derived from it,
`counter()` reproducing the formula exactly.

**Superseded, 2026-09-25: up/down and left/right are two separate controls,
not one.** This section used to read the `up arrow`/`down arrow` at
`(117, 84)`/`(117, 167)` as cycling all sixteen tiers one at a time, on the
reasoning that `CellMode_Definition.xml` authors no left/right arrow image -
and, following that same reasoning, `GridSelection::update` left `Left`/
`Right` unbound entirely. Both are wrong: play of this build
reported left/right dead on this screen, and measuring live against PPSSPP
settled it the other way - `Up`/`Down` page by a full four-hex row and
`Left`/`Right` step one tile within the page, and **neither wraps**, both
clamp at their own boundary (the deck's own ends for `Up`/`Down`, the current
page's own ends for `Left`/`Right`). See "Measured against PPSSPP,
2026-09-25" below for the full walk. `GridSelection::page_step`/`tile_step`
(`crates/ui-screens/src/campaign/pointer.rs`) carry the corrected arithmetic;
`GridSelection::step` (wrapping, one tile) is kept only for HD/Fury's own
one-tile-per-page flyer pager, which reuses this same model with
`per_page` set to `1` - see [Wipeout HD/Fury: `Grid Selection` is not a hex
grid of tiers](#grid-selection-is-not-a-hex-grid-of-tiers---it-is-a-flyer-pager)
below.

| Thing | Where | Authored as |
| --- | --- | --- |
| up / down arrow | `(117, 84)` / `(117, 167)` | same `pulse_assets.mip` sub-rects `Track Creation` uses |
| honey counter | `(135, 167)` | `"{first}-{last} / {total}"`, template `"1/1"` |
| four hex tiers | staggered diagonal, `(65,145)`/`(95,126)`/`(125,107)`/`(155,88)` | `Medal_0_0`..`Medal_3_0` / `Outline_0_0`..`Outline_3_0`, `GridController MaxX="4" MaxY="1"` |
| detail panel | `(270, 93)` area, `204x110` backing | `BGgradient`/`BGhexgrid`, `Title`/`Medals`/`Points`/`Required` |

Measured off the real `CellMode_Definition.xml` (`just wad cat
"data/images/pulse-psp-usa.chd:PSP_GAME/USRDIR/Data.wad"
'Data\Plugins\PI001\GUI\CellMode_Definition.xml'`, expanded through
`oag_tables::fexml::text`): the four hex positions are a diagonal stair, not
a row - `+30x`/`-19y` per step, `19` being half the hex's own `38` vertical
pitch. Confidence 95, direct read.

### Two `GridController`s, and only one is drawn

The XML authors **two** `GridController`s at the same position, both naming
`Medal_0_0`..`Medal_3_0` identically: `Grid` (`focus="true"`, its four hexes
carry a staggered `delay="0.2"/"0.4"/"0.6"` reveal) and `Grid1`
(`startenabled="false"`, otherwise byte-identical minus the `delay`
attributes). `oag_ui::screen::Screens::collect_widgets` gained a
`"gridcontroller"` arm for this file - **the tag was previously unhandled
and every widget inside one, on either screen, was silently dropped** - and
that arm skips any controller whose own `startenabled` reads `"false"`.

**Why skip rather than merge**: `screen.images` is a flat `Vec` with no
notion of which controller a name came from, so collecting both would have
one tier's hexes silently overwrite the other's under the same key. Which
of "crossfade buffer for paging" and "the settled state after `Grid`'s own
entrance animation finishes" `Grid1` actually is was not resolved - neither
matters to what is drawn, since only the enabled one ever is. Confidence 60
on "harmless to skip"; open at 50 on what `Grid1` is *for*.

### Medal/points figures, 2026-09-14

**No longer always the fresh-profile reading.** `GridSelection_Update` binds
`Medals` to `Grid_CountMedalsAtLeast(grid, 0) / Grid_CellCount(grid)` and
`Points` to `Grid_PointsEarned / Grid_PointsPossible` - both read a saved
record, which now exists (`records.toml`'s `[[campaign]]` table, see
`docs/architecture/persistence.md`). `oag_ui_screens::campaign::GridSummary::from_grid_with_medals`/
`CellSelection::with_medals` take a `Fn(&str) -> Option<Medal>` keyed on a
cell's own `name`, and `crates/game/src/app/campaign_stage.rs` feeds it
from `Session::records` - a snapshot read once when the screen opens, the
same "read once" choice the sixteen grid files themselves already make.
`GridSummary::from_grid`/`CellSelection::new` still exist for a caller with
no store to read - `crates/game/src/capture/menu_page.rs`'s headless
`--menu-page grid-select`/`cell-select` capture, which draws a page in
isolation with no `Session` behind it - and draw the fresh-profile numbers
exactly as before: `"00/{cell_count:02}"` and `"000/{max_points:03}"`.
`Required` was always real - `grid.required_points`, or `FE_NA` on
`grid15`'s own `0` - since it is authored on the grid itself, not derived
from a save.

**Superseded, 2026-09-14: `Title` resolves through a real per-grid
idstring, not `grid->name` drawn raw.** The reading above had it backwards -
`GridSelection_Update` binding `Title` to `grid->name` directly is still
what the decompile shows, but the disc's own English `entries.xml` carries
one idstring per grid, spelled `Grid0`..`Grid19` (capitalised, matching
`grid->name`'s own spelling with its first letter upper-cased): `Grid0`
answers `"Grid 1"`, `Grid4` answers `"Grid 5"`, and - not derivable from a
`"Grid {n+1}"` formula - **`Grid12`..`Grid15` answer `"Phantom Grid
1"`..`"Phantom Grid 4"`**, not `"Grid 13"`..`"Grid 16"`. `Grid16`..`Grid19`
exist too (`"Download grid 1"`..`"4"`), for DLC grids this build's sixteen
shipped ones never reach. `oag_ui_screens::campaign::draw::grid_title` looks the
capitalised name up directly (`strings.get(&id)`), falling back to the raw
`grid->name` on a miss - the same visible-absence rule every other label on
this screen already follows. This also very likely settles `race-campaign.md`'s
own open `Group="1"` field on `grid12`..`grid15`: it is plausibly what
selects the `"Phantom Grid N"` naming rather than `"Grid N"`, though that
binding itself was not traced this pass - the string table entries were
found by inspection, not decompilation, so this is a strong correlation
(`Group` is set on exactly the four grids with the alternate name) rather
than a proven mechanism.

## Grid tiers and cells lock and unlock, 2026-09-14

**Superseded.** This section used to say every tier draws open because this
build had no per-cell save to sum `Grid_PointsEarned` from - that save now
exists (`records.toml`'s `[[campaign]]` table, see the "Medal/points
figures" section above and `docs/architecture/persistence.md`), and
`docs/ghidra/functions/psp-pulse-usa/race-campaign.md`'s "Unlock rules, cell
and tier" traced the actual glyph rule in full, on both screens:

```
tier lock glyph visible  ⟺  grid.locked != 0
                        AND  this grid's own Grid_PointsEarned == 0
                        AND  NOT (previous tile's earned >= previous tile's required)

cell lock glyph visible  ⟺  cell.locked (absent defaults to true) != 0
                        AND  Cell_BestMedal(cell) == 0xff
                        AND  no hex-adjacent cell has a medal either
```

`oag_ui_screens::campaign::GridSelection::tier_shows_lock`/`CellSelection::cell_shows_lock`
implement both exactly, the six-neighbour cell check against
`g_anCellNeighbourOffsets`'s own two-parity table included, and
[`Lock_x_y`/`Lock_n_0`](#lock_x_ylock_n_0-now-draw-three-linen-titles-still-do-not)
now draws under it on both screens - see that section for which widgets
still do not.

**Confirming a locked tile also refuses, on both screens - chosen, not
measured.** `crate::app::session::campaign::handle_campaign` reuses the
identical glyph predicate to swallow a `Confirm` on a locked tier or cell,
logging why rather than opening `Cell Selection`/launching. This is *not* a
decompiled mechanism: no PI001 function this project has read
(`CellSelection_CommitSelection`, `GridSelection_CommitSelection`,
`StateMachine_TransitionTo`) ever refuses the transition on either `Locked`
byte - only a live PPSSPP capture measured that confirming a locked tile
does nothing (see "Grid-tier locking is not cosmetic in the original"
below), and the real refusal was narrowed to an un-decompiled function
(`0x088c8a10`) upstream of the state machine, not found in this pass. Reusing
the glyph's own predicate reproduces the *measured behaviour* without
claiming to have found the *mechanism*.

## `Cell Selection`: the 32-slot staggered hex grid

`GridController name="Grid"` at `(35, 40)`, `MaxX="7" MaxY="5"` - the bounding
box, not the cell count. Columns sit `30px` apart (`x = 35 + 30n`), odd
columns staggered `19px` down (half the `38px` row pitch), and the authored
column heights are `5, 4, 5, 4, 5, 4, 5` - 32 hex positions total, filled to
whichever 8-16 of them the selected grid's own cells actually name (parsed
off each cell's `grid0_x_y`-shaped name, `Cell::grid_coords`).

`oag_ui_screens::campaign::CellSelection` reads the selected `(x, y)` position
straight off the disc-resolved `Medal_{x}_{y}`/`Outline_{x}_{y}` widgets -
no stagger formula is reimplemented in Rust, since the widget's own already-
offset-resolved `x`/`y` *is* the pixel position. Movement (up/down/left/
right) is a nearest-neighbour search over the *occupied* cells' own `(x, y)`
grid coordinates (not screen pixels), picking whichever other cell has the
most positive dot product with the pressed direction and, among ties, the
smallest perpendicular offset. **Chosen, not measured**: the original's own
directional adjacency on a staggered hex grid was not traced, and this
reduces to "the nearest cell roughly that way" without needing the stagger
spelled out a second time.

### The detail panel

**`Title`/`Track Line` resolve through the disc's own string table,
2026-09-14 - superseding the raw-string reading this table used to give
both.** `docs/ui/campaign-screens.md`'s own PPSSPP measurement (below) found
the previous reading backwards: a `Race` cell reads `"SINGLE RACE"`, not the
raw enum spelling, and `Track Line` reads the circuit's display name, not
the raw `NN_Track` id. `oag_ui_screens::campaign::draw::cell_title` mirrors
`crate::menu::mode_label`'s own `MSC_EVENT_*`-head-before-the-colon reading
for the six modes this engine implements, plus `MSC_EVENT_HTH` for
`Head2Head` (present on disc, resolved the identical way, but unmeasured
against a live frame - no capture reaches that mode). `Custom Grid`/`AI
Race`/an HD `Other` mode still fall back to the raw spelling, since neither
authors an `MSC_EVENT_*` entry at all.
`draw::track_line` calls `strings.get_or_id(&cell.track)` directly - Pulse's
single copy of the string table needs no `CircuitNames` fold to reach it,
unlike Wipeout HD's (see `oag_ui::language::CircuitNames`'s own doc).

| Widget | Source | Shown for |
| --- | --- | --- |
| `Title` | the localised mode name (`cell_title`) - raw spelling only for `Custom Grid`/`AI Race`/`Other` | always |
| `Track Line` | the circuit's own display name (`strings.get_or_id(&cell.track)`), or `"{n} Races"` off `tournament_tracks.len()` for `Tournament` | always |
| `Line1` | `cell.class` (raw string - `"Zone"` on a Zone cell, not a speed class) | all but Zone |
| `Line1 Title` | `RC_SC` (`"Speed class"`) | all but Zone |
| `Line2` | `cell.laps`, or `RC_INF` when absent/zero/Zone | always |
| `Line2 Title` | `RC_LAPS` (`"Laps"`) | always |
| `Line3` | `FE_ON`/`FE_OFF` off `cell.weapons` | Race / Head2Head / Tournament only |
| `Line3 Title` | `RB_WEAP` (`"Weapons"`) | same as `Line3` |
| `Line6` | the selected cell's own saved points over `Medal::Gold.points()`, `"0/3"` with no saved medal | always |
| `Line6 Title` | `ER_POINTS` (`"Points"`) | always |
| `Line7` | `IG_HUD_GOLD`/`SILVER`/`BRONZE` for a saved medal, suffixed `"(<rung>)"` when the medal's own difficulty is known, `MSC_NONE` otherwise | only when `Target0..2` are not (see below) |
| `Line7 Title` | `IG_HUD_BEST` (`"Best"`) | same as `Line7` |
| `Target0..2` | `cell.gold`/`silver`/`bronze`, formatted as `M:SS.CC` for Time Trial/Speed Lap, a plain number otherwise | Time Trial / Zone / Elimination / Speed Lap only |
| `Target0..2 Title` | `IG_HUD_TARGET`, resolved | same as `Target0..2` |
| `Target0..2 Image` | the gold/silver/bronze swatch (`0xfffaeb38`/`0xffdae3e4`/`0xffdf942f`) | same as `Target0..2` |

**`Line7`/`Target0..2` are mutually exclusive, not additive, 2026-09-14** -
see "A cell's detail panel: `Best`/`Target` looks mutually exclusive" below,
whose finding this now implements: `Line7`/`Line7 Title` draw only when
`targets_visible` is false, sharing the row `Target0..2` would otherwise
sit in.

**`Line7`'s difficulty suffix, `pulse-cellsel` lane, 2026-09-28.** Pulse
cells never author `PI_Cell.difficulty_targets`, so this build's own
`Store::record_campaign` used to gate recording a difficulty on that field
existing at all - `None` on every Pulse cell by construction, since the
medal a Pulse cell earns never varies by difficulty. `CellSelection_CommitSelection`
(`0x088d6138`) decompiles to something narrower and unconditional: it
persists the screen's own *browsed* rung (`Profile_SetDifficultyRC`) on every
Confirm, on every cell, as metadata alongside whichever medal that race
earns - never a gate on the medal itself. `Session::handle_campaign` no
longer filters on `difficulty_targets`, and `CellSelection_PopulateDetail`'s
own `"%s (%s)"` format (`0x088d68d8`) is reproduced by
`oag_ui_screens::campaign::draw::medal_line` - `"Gold (Medium)"`, not a bare medal
word, once the saved row knows its own rung. See
`docs/ghidra/functions/psp-pulse-usa/race-campaign.md`'s "The
`record+8`/`record+9` write" and "The `DifficultyRC` persisted rung"
sections for the full decompile, including the corrected tie-break
(`Store::record_campaign`'s own "harder rung wins outright" reading was
wrong on a strict medal improvement, which overwrites the stored difficulty
unconditionally - even downward - rather than comparing it at all).

**The row dividers (`line bg1`/`2`/`3`, drawn as a `Fill` pair per stripe)
draw one per *visible* row, not four unconditionally, 2026-09-14** - a
`Race` cell shows three (`Line1`/`2`/`3` all visible), a `Time Trial` cell
two (`Line3` hidden). `line bg4` never draws: nothing ever populates `Line4`
to sit above it.

`targets_visible`/`weapons_visible` reproduce
`CellSelection_PopulateDetail`'s own gating exactly:
`docs/ghidra/functions/psp-pulse-usa/race-campaign.md` documents the target
column hidden for `Race`/`Tournament`/`Head2Head` (a finishing position is
implicit there) and shown for the four modes that need an explicit number.

**A regression caught by looking at the capture, not by a pre-existing
test**: the `Target0..2 Image` swatches used to draw *unconditionally*, in
the general per-widget pass that also draws the hex grid and the panel's
rules - nothing excluded them there, only the second, gated pass that draws
them properly. A `Race` cell showed all three medal-colour hexes regardless.
Fixed; `crates/ui-screens/src/campaign/tests.rs`'s
`race_draws_no_target_swatch_even_though_the_sprite_resolves` is the
regression test, built with a sprite closure that actually resolves a
`Placed` rather than the other tests' `&|_| None` - which hid the bug in
the first place, since an unconditionally-drawn widget and a correctly-
gated one look identical when neither ever reaches a real sprite draw.

### `Lock_x_y`/`Lock_n_0` now draw; three `Line{n} Title`s still do not

**`Lock_x_y`/`Lock_n_0` moved out of this list, 2026-09-14.** `race-campaign.md`'s
own "what is not determined" scored `Locked` at 50 and said not to implement
a lock from it - a later pass traced its actual consumer in full (see "Grid
tiers and cells lock and unlock" above), so this build now draws it under
that measured rule on both screens rather than leaving every cell and tier
open.

- **`Line1`/`Line2`/`Line3`/`Line6`/`Line7 Title`, on `Cell Selection`, also
  moved out of this list, 2026-09-14.** They resolve to real idstrings -
  `RC_SC`/`RC_LAPS`/`RB_WEAP`/`ER_POINTS`/`IG_HUD_BEST` - found by reading
  the disc's own English `entries.xml` for the exact label text the
  PPSSPP frames show (`"Speed class"`, `"Laps"`, `"Weapons"`, `"Points"`,
  `"Best"`), not by decompilation: `CellSelection_PopulateDetail`'s own
  table (`race-campaign.md`) still names `Line1`..`Line8` as *values* only,
  never their `Title` companions, so which idstring belongs to which row is
  this build's own reading of the string table's contents, not a traced
  binding. `RC_SC`/`RC_LAPS` sit in the same `RC_`-prefixed family as
  `Medals`/`Points`/`Required Title` already confirmed on `Grid Selection`
  (`RC_GM`/`RC_TP`/`RC_PN`); `RB_WEAP` is corroborated independently -
  `docs/formats/race-setup.md` already names it the `Single Player` screen's
  own `Weapons` row, same `FE_ON`/`FE_OFF` values; `ER_POINTS` is the one
  plain `"Points"` entry in the whole table with no `RC_`-family
  alternative. `Line7 Title` (`Best`) draws only when `Target0..2` do not -
  see "A cell's detail panel: `Best`/`Target` looks mutually exclusive"
  below, whose finding this implements.
- **`Line4`.** Never appears in `PopulateDetail`'s own table at all. Still
  blank.
- **`Line5`/`Line8`.** Both `Cell_SavedRecord` - the saved best this build
  has no record for - sharing one offset (`Item OffsetX="260" OffsetY="180"`,
  the same swap idiom `race-setup.md` documents for `Single Player`'s
  `Zone`/`DifficultyNaText`). Still blank, and so are their own `Title`
  companions - no idstring was found for either.

## Confirming a cell launches, 2026-09-14

The launch path traced (`docs/ghidra/functions/psp-pulse-usa/race-campaign.md`'s
"how a campaign event launches") and wired the same afternoon:
`session::campaign::handle_campaign` reads the confirmed cell and hands it to
`Session::launch_campaign_cell`, which resolves the cell's own track and
mode against the open source, refuses a mode this engine cannot run
(`Tournament`, `Head2Head`, `Custom Grid`, `AI Race` - logged, `Cell
Selection` stays open), and opens `Team Selection` the same way the RACE
page's own START row does - every authored cell carries `ShipChoice="Yes"`.
Confirming a team launches the race with the cell's own track/mode/class/
laps/kill target, and a finished or escaped run's medal is evaluated against
the cell's own gold/silver/bronze targets and folded into `records.toml`'s
new `[[campaign]]` table - see `docs/architecture/persistence.md`. See that
page and `crates/game/src/app/session/campaign.rs` for the full mode-by-
mode detail; this page stays about what draws.

**Not launched from a cell: the AI difficulty curve.** A campaign cell's own
`skill`/`skillEasy`/`skillHard` (`AI_ResolveSkillScale`) is not
implemented, so a campaign race still uses the ordinary `[ai] difficulty`
setting. Chosen, not measured, and logged when it happens.

**HD and Omega's `Grid Selection` is measured (2026-12-22):** the locked
flyer's screen turns its forward redirect off, so Confirm does nothing and
plays no cue
([race-campaign.md](../ghidra/functions/ps3-hdfury-eu/race-campaign.md),
"`Grid Selection`'s own gate").

**A locked tile refuses `Confirm` outright, 2026-09-14** - `handle_campaign`
checks `GridSelection::selected_is_locked`/`CellSelection::selected_is_locked`
before either arm above runs, logging why and leaving the screen where it
was rather than opening `Cell Selection` or `Team Selection`. See "Grid
tiers and cells lock and unlock" above for the predicate and why this is
chosen, not measured, on the exact refusal mechanism.

**Omega launches through the same function, 2026-09-30.** The mapping above is
`oag_raceplay::campaign::launch::plan_cell` (cell and a circuit resolver in; mode,
circuits, class, laps, kill target out) and `Session::launch_campaign_cell`
applies its plan. A disc-backed test holds Omega's 167 parsed cells to it; see
[`omega-status.md`](../formats/omega-status.md#campaign-confirming-a-cell-starts-its-race-2026-09-30)
for what a walk found (no `Team Selection`, no EndRace screens yet).

`Cell Help` (the PSP's `triangle`, the PS2's `circle`: see "Back and Help on the PS2") is modelled
as a boolean toggle (`CellSelection::help_open`) that suspends movement while open, matching
the disc's own `Watch` element redirecting every directional press back to
`Cell Help` while it is the present screen. The overlay draws as a panel over the page.

## The hex look, 2026-09-14: an outline always, a medal-colour swatch only where earned

**Superseded: this build used to draw `hex_filled.mip` on every hex, on both
screens, unconditionally.** `docs/ghidra/functions/psp-pulse-usa/race-campaign.md`'s
`CellSelection_PopulateGrid`/`GridSelection_PopulateTiles` pseudocode names
two widgets at every slot with two different jobs: `Outline_x_y` (base hex,
always drawn) and `Medal_x_y` (a colour swatch, drawn only where a cell/tier
has actually earned a medal or points - `draw_medal_colour`/`if pointsEarned
!= 0`). `oag_ui_screens::campaign::draw::{grid_draw_list, cell_draw_list}` now
follow that: `Medal_x_y` is skipped entirely (`Outline_x_y` still draws)
unless `CellSelection::medal_at`/the tier's own `GridSummary::medal_tier`
says otherwise, and the swatch that does draw is tinted per the medal tier
(`medal_argb`).

**The swatch's colour is measured (2026-10-17).** Both
`CellSelection_PopulateGrid` and `GridSelection_PopulateTiles` build the
three-entry table `0xfffaeb38`/`0xffdae3e4`/`0xffdf942f` (gold, silver,
bronze) from immediates, the same values the panel's `Target0..2 Image`
swatches author, and the PS2 build reads the same twelve bytes from
`.data`. A cell takes its best medal's entry. A tier takes the entry its
**overall points** reach, not "any points means gold": gold only when every
point the grid offers is earned, silver from halfway between
`RequiredPoints` and the maximum (`(max - required) / 2 + required`,
truncating), bronze from `RequiredPoints`, and no swatch below it, even
though any points at all still hide the lock glyph. `grid0` (12 of 24
required) is therefore bronze at 12, silver at 18, gold at 24.
`GridSummary::medal_tier` implements it; the decompile, the per-grid
thresholds and the PS2 cross-check are in
[race-campaign.md](../ghidra/functions/psp-pulse-usa/race-campaign.md)'s
"The tier's medal colour". Confidence **90**, not runtime-verified: no
capture under `data/reference/psp-campaign-screens/` holds a medalled
profile.

**`Outline_x_y`'s own colour now resolves through `FEGlobals`, 2026-09-14.**
`Cell Selection`'s copy authors `i="FEGlobals->CM_HEX_Outline"`
(`Data\Plugins\PI001\GUI\Skin.xml`: `0x7F34ACC2`, a semi-transparent teal);
`crate::campaign::load` parsed `CellMode_Definition.xml` on its own before
this pass, with no fallback globals, so that reference never resolved and
the outline drew opaque white instead. `load` now takes the front-end
root's own globals as a fallback (`shell.globals` live,
`frontend.screens().globals` in a `--menu-page` capture) - the same
`Screens::from_xml_with_fallback_globals` idiom `crate::boot::screens::load_included_screens`
already uses for every other `LoadXML` include. `Grid Selection`'s own copy
of `Outline_x_y` authors no `FEGlobals->` reference at all, so its colour is
unaffected by this fix and stays the authored default.

### Pulse PS2: the hex cell textures need the `.mip` to `.pct` rewrite (commit `8812890a8`)

The PS2 pressing drew both grid screens' lock icons with no hex cell shape under them: `hex_filled.mip` and `hex_outline.mip`
never resolved, because `crates/game/src/campaign.rs` read them with `archives.read_name`, which tries only the PSP-declared name.
They now go through `oag_pulse::read_image`, which retries the PS2 build's `.mip` to `.pct` rewrite every other Pulse texture load
already gets. PSP output is unchanged. Nothing else on these two screens has been audited on PS2 beyond the selector position
(below) and the ticker clip (above).

## Back and Help on the PS2, and how `Cell Help` is laid out, 2026-11-20

A player on Pulse PS2 EU pressed the pad's top face button (Triangle) to leave `Cell Selection` and got
`Cell Help` instead, with its three paragraphs drawn over each other (GitHub issue 27). Three defects:

1. **The buttons are the PSP's on the PS2.** The model opened `Cell Help` on the triangle and left
   on the circle, on every pressing. The PS2 disc authors it the other way round, from two
   sources that agree:
   - `Cell Selection`'s own `Redirect` to `Cell Help` is `forward="triangle"` in the PSP's
     `CellMode_Definition.xml` and `forward="circle"` in the PS2's (`WADS2.WAD`), and the PS2's
     footer draws the triangle glyph beside `Back` and the circle beside `Help` (`--menu-page
     cell-select` on `pulse-ps2-eu.chd` shows it);
   - the PS2 executable parses `backward` and `cancel` to the triangle's pad bit, the PSP's to the
     circle's (`docs/ghidra/functions/ps2-pulse-eu/input.md`, "The divergence", confidence 90).

   `CellSelection::with_roles` takes both. The help button is read off the screen's own
   `Redirect` whose `goto` is `Cell Help` (`authored_cell_help` in `oag_game::app::campaign_stage`); the
   back button is `oag_title::FrontEnd::back_button(platform)`, from the new
   `FrontEnd::back_button_ps2` (Pulse: triangle; every other title and pressing: circle). Both reach
   the screen as `oag_ui::roles::Roles` ([back-and-help.md](back-and-help.md)). `Cell
   Help` itself still closes on cross, triangle or circle, as both discs' three `Redirect`s say.
   Confidence 90 for the buttons, 95 that the PS2 footer shows them. Not measured against a running
   PCSX2: both the redirect and the footer are the disc's own data.
2. **The paragraphs did not flow.** `Main Help`, `Speed Class Help` and `Event Help` author
   `PushHeight="true"`: each `y` (15, 10, 10 on the PSP) is the gap below the paragraph before.
   They were drawn at their raw `y`, all three near the panel's top. `Text::push_height` reads the
   attribute and `cell_help_draw` stacks the paragraphs by wrapped height (`oag_ui::font::wrap`
   over the primary face, times its line height). Against
   `data/reference/psp-campaign-screens/cell-help-overlay-t0.png`: the first line's centre and the
   gap between paragraphs agree within a pixel on the PSP's 480 by 272 grid (first line centre 25 against 24, the third paragraph 164 against 163.5).
3. **The panel was drawn under the page.** The overlay went into `Layers::chrome`, which paints
   below `Layers::body`, so the panel's own `0xE0000000` backdrop never dimmed the page and the
   page's rows drew over the text ("SINGLE RACE" through the paragraphs). It is now the end of the
   body. The original dims the page behind the panel
   (`cell-help-overlay-t0.png`); ours does the same.

**Checked on the other pressings and titles.** PSP: Back and Help are unchanged, the flow and
layer fixes apply. Pure ships no `CellMode_Definition.xml` (its campaign is the League and
Tournament chain), so it has no `Cell Help`. HD, Fury and Omega ship no `Cell Help` screen, so
`cell_help` is `None` there and the buttons stay the defaults; their stills are unchanged.

`Grid Selection`, the next screen in the flow, leaves on the same button (`GridSelection::with_roles`),
so a second triangle carries on to the main menu; `campaign_cursor_ground_truth::cell_selection_backs_out_on_the_pressings_own_button`
walks both. Escape and the secondary mouse button emit `Event::Back` directly and are unchanged; the keyboard's
Backspace, `Z` and `Y` are the circle button, so on the PS2 they open `Cell Help` and `V` (the triangle) leaves, as
the footer's key hint says.

The rest of the PS2 front end leaves on the triangle too: every screen that takes Back gets it from
the same resolver ([back-and-help.md](back-and-help.md)).

## Menu back, 2026-11-20 (CONTROLS > MENU BACK)

A request to use (B) rather than (Y) for back, with the default staying the original's.
`[controls] menu_back` is `original` (the default), `circle` or `triangle`
(`oag_title::prompts::MenuBack`); the CONTROLS row MENU BACK offers the three as words, because a button
glyph in the row would be exchanged by the very substitution the row controls.

**One resolver**: `oag_title::Title::menu_buttons(platform, choice, authored_help)` returns
`oag_title::prompts::MenuButtons`: the physical `back` and `help`, and whether footer glyphs are
exchanged. `original` returns `FrontEnd::back_button(platform)` and
the screen's authored Help with the footers as the disc draws them. Help is the
screen's authored button unless Back takes it, and then it is the button Back displaced.

| title and pressing | choice | back | help | footer glyphs exchanged |
| --- | --- | --- | --- | --- |
| Pulse PS2 | original | triangle | circle | no |
| Pulse PS2 | circle | circle | triangle | yes |
| Pulse PS2 | triangle | triangle | circle | no |
| every other title and pressing | original | circle | triangle | no |
| every other title and pressing | circle | circle | triangle | no |
| every other title and pressing | triangle | triangle | circle | yes |

(`oag_game::prompts::tests::the_choice_resolves_on_every_title_and_pressing`, and the pure table in
`oag_title::prompts::tests`.)

**How each screen follows**: every front-end screen model that takes Back holds
`oag_ui::roles::Roles { back, help }`, which `oag_game::Session` sets every tick from this resolver
(`Session::roles`, `roles_with_help`), so a change of the row applies at once. There is no input-layer
exchange of the face buttons: the circle is the circle everywhere, a screen asks `Roles::take_back`, and
a race that runs, photo mode and the replay viewer never ask. Which screen asks what, and what stays
physical, is the table in [back-and-help.md](back-and-help.md).

- A footer's glyph is a stand-in codepoint the disc authored for its own Back button, so
  `glyph_swap` exchanges the circle's and the triangle's stand-ins through the prompt substitution
  (`oag_ui::prompt::Substitution::exchanging` for the disc's glyphs, `oag_game::prompts::substitution`
  for PromptFont's and the keyboard's key). On Pulse's PS2 a `circle` choice draws the circle
  beside `Back` on every footer; on any pressing a `triangle` choice draws the triangle.
- Escape and the secondary mouse button emit Back directly and are unchanged. The keyboard's keys follow
  the pad's mapping as before: Backspace, `Z` and `Y` are the circle button, `V` the triangle.

**Checked.** `campaign_cursor_ground_truth::menu_back_circle_leaves_cell_selection_on_the_circle_and_moves_help_to_the_triangle`
drives Pulse PS2 EU's Cell Selection with `circle`: the circle leaves to Grid Selection, a second circle
leaves the campaign, the triangle opens Cell Help, and `original` keeps the circle on Help. A `triangle`
choice is drivable through `--drive` like the others (`press` names the physical button): the
disc-backed tests of the other screens run all three choices.

The LAN, online and join lobbies read the devices' presses (`Controls::device_presses`) against
`Roles::back` (`Lobby::set_back`).

## Pulse's medal hexagons filled from HD's atlas, 2026-11-12 (`oag.hd-medals`)

With the official mod `oag.hd-medals` on and a Wipeout HD disc on the search path, `Medal_x_y`
on Pulse's `Cell Selection` draws a frame of HD's `Hexmedal_HD` atlas in
place of the tinted `hex_filled` swatch (`oag_ui_screens::campaign::MedalArt`, chosen by the
mod's `[campaign-medals]`, `docs/tools/mods.md`). Mod off, or HD absent, draws the swatch:
`cell-select`/`grid-select` stills are byte-identical to before. `Grid Selection`'s tier hexagons
keep the swatch with the mod on too (2026-11-12): HD's Grid Selection has no tier medal
hexagons (`grid-select@N` stills, mod on against off: byte-identical).

- **Frame choice.** Tier row and difficulty block are `hd_medal_frame`'s (60 px frames, 61 px row
  pitch, 183 px block pitch, `DATA04`'s three-block copy read by
  `oag_game::campaign::read_hd_texture`; block-to-difficulty mapping confidence 90, HD's
  section above). A cell takes the block of its saved `best_difficulty`; one with none takes the middle
  block, through `CellSelection::medal_block_at`, which HD's own Cell Selection calls too (one
  rule). **Chosen, not measured**: Pulse's own default rung is medium.
- **Placement.** The frame is drawn at the slot's `Outline_x_y` rect (32 x 32 layout units),
  scaled 32/60, untinted, no offset: the same rect `tinted_medal_draw` fills with the swatch.
  Measured on a 1440 x 816 still (`--menu-page cell-select`, same record file, mod off against
  on, the top-left hexagon): the swatch's coloured extent is 92 x 80 px, the frame's 89 x 78, 2 px
  in from the left edge and 1 px from the top. Both hexagons are flat-topped.
- **Tiers.** Gold, silver and bronze rows read as pale yellow, grey-white and brown with the
  title's own shading baked in, so no tint is applied.
- **Omega, 2048.** Not wired: Omega's atlas is a `.gnf` with its own row order and the resolver
  refuses a title that is not HD's dialect; 2048 ships none. Checked, differs.
- **Capture caveat.** `--menu-page cell-select` on Pulse feeds the saved difficulty to the model
  only when art is on (it chooses the block); with the swatch the still keeps its old
  `Best  Bronze` row, where a live session reads `Bronze (Hard)`.

### A mod's own atlas, 2026-11-13 (`[campaign-medals] source = { mod = ... }`)

`MedalArt::Atlas` holds `rows` (the tier named by each row of a block), a frame size and a row
pitch; a title's atlas is built by `Atlas::of_title` (HD's 60/61 px grid, `hd_medal_frame` shares
`atlas_frame` with it) and a mod's by `Atlas::of_mod` (equal rows cut from the PNG, no gaps). The
frame is picked by the tier's **name** against `rows`, so a mod's platinum draws its own row. It
reaches the screens through `oag_game::campaign::medal_art::apply`, which is given the campaign
that is open: a mod that carries campaigns draws its art on those campaigns only
(`Installed::medals_for`; the disc's campaign keeps the swatches). Cell Selection only, as the
HD atlas; Pulse's target rows beside the hexagons keep their colour swatches. Test:
`a_mod_atlas_draws_the_row_its_tier_names_in_the_block_of_the_difficulty` (the frame),
`a_mod_with_its_own_atlas_draws_it_on_its_own_campaigns_screens` (the wiring) and
`a_mods_atlas_is_not_drawn_on_the_discs_campaign_or_another_mods` (the scope). Seen on
`--menu-page cell-select=oag.example-campaign/night-run` with `example-campaign`'s own
`ui/medals.png` (flat-topped hexagons, one pip per difficulty step).

## Captures

`--menu-page grid-select` / `--menu-page cell-select`
(`data/images/pulse-psp-eu.chd`, 480x272, not committed - game content):

- `grid-select`: `"CAMPAGNE DE COURSES"` (the disc's own French `FE_RACE_CAM`
  text - this machine's source offers no English table, so every screen
  falls back to French), four staggered hex tiers, honey `"1-4 / 16"`,
  panel showing `grid0`'s own live numbers - `"MÉDAILLES D'OR 00/08"`,
  `"TOTAL POINTS 000/024"`, `"POINTS REQUIS 12"` (`RC_GM`/`RC_TP`/`RC_PN`,
  resolved off the disc's own string table).
- `cell-select`: the 8-cell hex grid for `grid0` (its own `PI_Grid` names 8
  cells), selected on `grid0_2_1` - the *first* cell `grid_00.xml` lists,
  which this capture has no way to choose otherwise. Panel: `"RACE"` /
  `"16_TRACK"` / `"VENOM"` / `"3"` / `"OUI"` (weapons on) / `"0/3"` /
  `"NÉANT"` (no medal) - matching `grid0_2_1`'s own authored values
  (`track="16_Track" mode="Race" class="Venom" Weapons="on" ... laps="3"`)
  digit for digit against `race-campaign.md`'s own reading of the file.

### Recaptured after this pass's fixes, 2026-09-14

Same two flags, `data/images/pulse-psp-usa.chd` (English), `--size
1440x816`, kept at `/tmp/oag-drive/picture/ours-{grid,cell}-select.png` (not
committed - see the frontend handover thread for the durable copy's path).
Every string, lock and hex-fill change this page documents above is visible
side by side with `data/reference/psp-campaign-screens/`'s own frames on the
same fresh, zero-medal profile:

- `grid-select`: `"RACE CAMPAIGN"`, `"GRID 1"` (not `"GRID0"`), `"GOLD
  MEDALS 00/08"` / `"TOTAL POINTS 000/024"` / `"POINTS NEEDED 12"`, three of
  the four visible tiles showing a lock glyph over a plain outline hex (no
  fill) and the selected tile (`grid0`, `Locked="false"`) showing neither -
  matching `grid-selection-page1-grid0-unlocked.png` widget for widget.
  Still missing: the tip ticker and the button-legend footer row, neither
  implemented this pass (see [Open](#open)).
- `cell-select`: `"SINGLE RACE"` / `"Talon's Junction White"` (not `"RACE"`
  / `"16_TRACK"`), row labels `"SPEED CLASS"` / `"LAPS"` / `"WEAPONS"` /
  `"POINTS"` / `"BEST"`, all six non-selected occupied hexes locked (plain
  outline, padlock glyph) and the selected one (`grid0_2_1`, no `Locked`
  attribute - defaults locked) also showing its own lock glyph under the
  selector - matching `cell-selection-grid0-default-cell.png` on every text
  row. The `HELP`/`CHANGE DIFFICULTY` footer draws here (a mechanism outside
  `oag_ui_screens::campaign` this pass did not need to touch) but without the
  `Confirm`/`Back` legend the reference shows - not chased further this
  pass. The occupied-hex layout is still the two-column zigzag
  `crates/tables/src/race_campaign.rs`'s `grid_coords` parse produces from
  `grid0`'s own cell names, not the original's diamond - see "The 8-cell hex
  layout is a diamond" below, unchanged by this pass since the coordinates
  are the disc's own, not a rule this build could choose differently
  without inventing one.

## Measured against PPSSPP, 2026-09-14

**PPSSPP v1.20.4 (SDL build), `pulse-psp-usa.chd`, Xvfb `:97` at 960x544 (twice
the PSP's 480x272, the `selection-screens.md` convention), `import -window
root`.** The memory stick already carried a profile from an earlier session on
this machine (state went `Show Logo` -> `RemoveMemoryStickWarning` ->
`AutoLoadProfileCheckScreen` -> `Main Menu` with no name/tag entry), so
**`TournamentLoad`'s autosave dialog (`MSC_SQ_MSG7`) never appeared** - a
legitimate negative result, not a skipped step: the SDL build persists
`~/.config/ppsspp/PSP/SAVEDATA/`, and this stick's is not fresh. The profile
carries no campaign medals, so grid1 onward reads as freshly locked regardless.
Fifteen frames, kept under `data/reference/psp-campaign-screens/` (gitignored,
not committed): `grid-selection-*.png`, `cell-selection-*.png`,
`cell-help-overlay-*.png`, and this build's own `ours-grid-select.png` /
`ours-cell-select.png` (`--menu-page grid-select` / `cell-select` on the same
`pulse-psp-usa.chd`, matching the emulator rather than `pulse-psp-eu`).

**State names, confirmed live**: `Grid Selection`, `Cell Selection`, `Cell
Help` - exactly the three names this page and `race-campaign.md` already
assumed. `Main Menu`'s row 1 (the default cursor) is `RACE CAMPAIGN`, matching
`scripts/psp-drive.py`'s own `tap(dbg, "down")  # RACE CAMPAIGN -> RACEBOX`
comment - a single `cross` from a fresh `Main Menu` enters the campaign
directly.

### The `Selector` misalignment, measured off the assets directly

**A user playing this build reported "the selected hexagon is misaligned" on
`Cell Selection`; this section is that report turned into numbers.** The
mechanism: `oag_ui_screens::campaign`'s `hex_position` (`crates/ui-screens/src/campaign.rs`)
draws the `Selector` widget with its own top-left placed exactly at the
selected `Medal_x_y` hex's own resolved top-left. That is only correct if
`Selector` and `Medal_x_y`/`Outline_x_y` are the same size - they are not,
and the XML says so directly.

**The two source textures, read from the disc, header bytes and pixel
content both** (`just wad cat ... 'Data\FE\Images\hex_filled.mip'` /
`hex_outline.mip`, decoded by hand against `crates/texture/src/texture.rs`'s
own documented header layout - 4bpp/8bpp indexed, GE-swizzled per `+0x07`
bit 0, unswizzled with `oag_formats::swizzle::unswizzle`'s exact algorithm
before palette lookup):

| Asset | Native size | Non-transparent content bbox | Content size | Content centre (from its own top-left) |
| --- | --- | --- | --- | --- |
| `hex_filled.mip` | 32x32, 4bpp | `(0,2)`-`(32,30)` | 32x28 | `(16, 16)` - exact canvas centre |
| `hex_outline.mip` | 32x32, 8bpp | `(0,2)`-`(32,30)` | 32x28 | `(16, 16)` - exact canvas centre |
| `Selector` (crop of `pulse_assets.mip` at `U=114,V=75`, both screens author the identical `x="30" y="95" TxtrWidth="42" TxtrHeight="43"`) | 42x43, not swizzled | `(5,9)`-`(37,37)` | 32x28 - **the same shape and size as the hex art**, just embedded in a bigger canvas | `(21, 23)` |

**The glow art is the same 32x28 hex, just padded into a larger canvas -
the padding is the entire bug.** `Selector`'s own visible content-centre
sits `(21-16, 23-16) = (+5, +7)` PSP-native pixels right and down from its
own canvas's top-left-aligned position relative to a hex's, because both
widgets are placed at the same screen point (`hex_position`'s return value)
but `Selector` carries 10 extra pixels of width and 11 of height that this
build's code does not account for. Confidence **92** - both numbers come
directly from the shipped texture bytes via the project's own documented
decode (swizzle flag, palette, indices), not a screenshot estimate, and the
two hex sources (filled and outline) agree on the target's own geometry
to the pixel.

**Reproduced exactly in this build's own captures, both screens.** Crop
`ours-cell-select-selector-misaligned.png` and
`ours-grid-select-selector-misaligned.png` (in
`data/reference/psp-campaign-screens/`, alongside
`asset-hex_filled-32x32.png` / `asset-hex_outline-32x32.png` /
`asset-selector-crop-42x43.png`, the three decoded textures above): the
selected tile shows two visibly offset hexagons, a larger filled one at the
authored top-left and a smaller outlined one shifted down-right of it -
the `Selector` sitting exactly where the maths above predicts. Confidence
95 - the direction and rough magnitude match the asset arithmetic on sight,
on two independently-captured screens.

**The original's own frames show no such artifact** - a single clean
glowing hex, both on `Grid Selection` and `Cell Selection`
(`cell-selection-grid0-default-cell.png`,
`grid-selection-page1-grid0-unlocked.png`). Since the same oversized
`Selector` sprite is what the original draws too (same `.mip`, same 42x43
crop - this is one shared asset, not a per-build difference), the original
must be compensating for the size delta somehow before drawing it -
**most likely by centring `Selector` on the target hex rather than
matching top-left corners**, which only needs an offset of `(-5, -7)`
applied to what `hex_position` returns today to close the gap exactly.
This is inferred from the asset geometry and the absence of the artifact,
**not runtime-traced**: no PPSSPP breakpoint was taken on the native
positioning code this pass (out of this pass's scope - the breakpoint
budget went to the launch trace in `race-campaign.md`), so whether the
original centres on the sprite's own canvas, on its content bbox, or does
something else that happens to land in the same place is open. Confidence
**60** on "centring by half the size delta" as the *mechanism*, separate
from the 92/95 above on the *measurement*, which does not depend on this
guess being right.

**Grid Selection's own `Selector` node is authored twice**, at the same
`(30, 95)` position/size both times - once inside the enabled `Grid`
`GridController` (spelled `<aImage c="Selector">` in the dictionary-decoded
XML, an odd tag name worth a second look some other pass) and once more as
a `LeftLayer`-level sibling of both `GridController`s. `Cell Selection`
authors only the second form. Since both instances carry identical
numbers, this does not change the finding above, but it is the same
duplicate-declaration shape `campaign-screens.md` already flagged for
`Grid`/`Grid1`, now seen on a third widget.

### Grid origin, pitch and stagger - corroborated, not re-measured

The hex origins/pitch this page already documents (`Grid Selection`'s
`(65,145)/(95,126)/(125,107)/(155,88)` diagonal, `Cell Selection`'s `(35,
40)` `GridController` origin with 30px columns and a 19px stagger) come
from the XML directly and are re-derivable from `crates/ui-screens/src/campaign/
tests.rs`'s own miniature fixture, which mirrors the real file's container
nesting exactly - `Item`/`GridController` offsets accumulate the way
`oag_ui::screen::Screens::collect_widgets` sums them: for `Medal_0_0`,
`LeftLayer(0,0) + Item(35,50) + Item(30,19) + Image's own (0,76)` = `(65,
145)`, matching the table exactly once the innermost `Image`'s own `x`/`y`
(added by `image_from_node`, not a further `OffsetX`/`OffsetY`) are summed
in too. A rough visual cross-check against both PPSSPP
captures (hex centres eyeballed to the nearest few pixels, not
edge-detected) is consistent with a ~30px column pitch on both screens;
a pixel-exact re-measurement of the *original's* own render was not done
this pass beyond that, since the XML numbers are already a direct read
of the same file the original executes, not a separate guess this build
could disagree with independently of the `Selector` bug above.

### The three headline differences from this build

1. **`Grid Selection`'s `Title` reads `"GRID 1"`, `"GRID 5"`, `"GRID 9"` -
   never the raw `grid->name`.** `grid-selection-page1-grid0-unlocked.png`
   shows `"GRID 1"` for `grid0`, `grid-selection-page2-grid1-4-locked.png`
   shows `"GRID 5"` for `grid4` (page `5-8 / 16`, i.e. flat index 4, 1-based
   in the title), and the page-3 burst shows `"GRID 9"` for `grid8`. This
   build's `ours-grid-select.png` reads `"GRID0"` (the raw name, capitalised
   by the font, the `0` reading as an `O`) - the exact gap
   `campaign-screens.md`'s own "`Title` is the grid's own raw name" section
   already flagged as unmeasured. **The reading there was backwards**: the
   game does show a friendlier `"GRID N"` (1-based), not the raw name - the
   XML's own `string="GRID 1"` template is not a runtime placeholder pattern
   after all, or a second, unlocated formatting/lookup step turns
   `grid->name` into it. Confidence 90 the *display* is `"GRID N"` (three
   separate grids read on screen, digit for digit); confidence 50 on *how*,
   since no breakpoint was taken on `GridSelection_Update` this pass (out of
   scope - the priority breakpoints were `CellSelection`'s, per the
   assignment).
2. **`Cell Selection`'s `Title` is a localised mode name, not
   `cell->mode`'s bare enum spelling.** A `Race` cell
   (`cell-selection-grid0-default-cell.png`) reads `"SINGLE RACE"`; a `Time
   Trial` cell (`cell-selection-grid0-time-trial-cell.png`) reads `"TIME
   TRIAL"`. `"TIME TRIAL"` is consistent with either reading (it's the enum
   name, capitalised), but `"SINGLE RACE"` is not - `g_mode_name_table` names
   value 3 `"Race"`, and `"Single Race"` is the *Racebox's* `RACE TYPE`
   label for the same mode (`selection-screens.md`/the front-end capture
   never named this screen's own copy of the string). This build's
   `ours-cell-select.png` reads `"RACE"` - the raw table entry,
   uppercased by the same font, per `campaign-screens.md`'s own documented
   binding. Confidence 88 - two cells read on two different discs' worth of
   mode text disagree the same way runtime-vs-static already does elsewhere
   in this doc, and `"Single Race"` matching the Racebox's own wording is a
   second, independent corroboration it's a shared localised string rather
   than a coincidence.
3. **The `Track Line` shows the circuit's own display name, not the raw
   XML string.** The default cell resolves to `grid0_3_1` (`track="03_Track"
   mode="Race" class="Venom" Weapons="on" laps="3"`, matched digit for digit
   against `grid_00.xml`) and the panel reads `"Moa Therma White"` - `03_Track`
   is `Moa Therma` per `ppsspp-debugger.md`'s own name-to-directory note.
   Moving down one row selects `grid0_3_2` (`track="16_Track" mode="Time
   Trial" ... Gold Target="11500"`) and the panel reads `"Talon's Junction
   White"` - `16_Track` is Talon's Junction, this project's own reference
   track. This build's `ours-cell-select.png` reads `"16_TRACK"`, the raw
   string, exactly as `campaign-screens.md`'s existing captures section
   already documented for `grid0_2_1`. Confidence 92 - two tracks on two
   different cells resolve to their known display names exactly, with no
   name-to-directory ambiguity on either.

### Corroborated, not contradicted

- **The three stat rows on `Grid Selection` match this build's own numbers
  exactly**, both grids read: `grid0` shows `Gold medals 0/8`, `Total points
  000/024`, `Points needed 012`; `grid4` (`"GRID 5"`) shows `0/16`, `000/048`,
  `028` - both pairs match `race-campaign.md`'s table
  (`Cells`/`Max points`/`RequiredPoints`) and this build's own
  `ours-grid-select.png` reading for `grid0`. Confidence 95.
- **The honey counter's formula is right.** `"1-4 / 16"` on page 1, `"5-8 /
  16"` and `"9-12 / 16"` on the pages reached by `down`, matching
  `index*4+1, index*4+4, max*4+4` exactly.
- **`down`/`up` on `Grid Selection` move a full page (+/-4 index); `left`/
  `right` move one tile within the current page.** Not previously measured:
  a `down` from `grid0`'s page landed directly on `"GRID 5"` (index 4), not
  `"GRID 2"`, and a `right` from `grid0` landed on `"GRID 2"` (index 1). This
  settles which control is the paging one and which is the per-tile one -
  both were assumed to be up/down in the prose above the "Two
  `GridController`s" section, which is not what was pressed. Confidence 90,
  directly observed. **`left`/`right` were never wired to anything in this
  build at all until 2026-09-25** - see "Measured against PPSSPP,
  2026-09-25" below for the fix and the fuller walk (whether either
  direction wraps, and whether a page turn keeps the same slot).
- **No visible crossfade at a page turn, down to the earliest captured
  frame (~50 ms after the press).** Four bursts, one as tight as `wait 0.05`
  before the first shot, all show the new page already fully rendered - no
  half-opacity, no partial reveal. This is *evidence toward* "`Grid1` is a
  pre-settled buffer swapped instantly" over "a crossfade", but does not
  fully rule out a transition faster than this capture's ~50 ms floor.
  Confidence 60 on the reading, 90 on the observation itself.
- **`Cell Help`'s overlay is static.** Two frames a second apart
  (`cell-help-overlay-t0.png` / `-t1s.png`) are pixel-identical apart from the
  independently-scrolling tip ticker bleeding through underneath - no
  scroll animation fired in this window, consistent with this build's
  planned "a static overlay would be honest" approach in [Open](#open)
  below. It draws as a **semi-transparent panel over the still-visible,
  darkened `Cell Selection` screen**, not a full-screen replacement, and
  the button-icon glyphs at the bottom render as plain circles rather than
  face-button icons in this PPSSPP build - almost certainly a font/icon
  substitution specific to the emulator's UI font, not a reading of real
  hardware, and not a claim about the original console's own rendering.
- **`AI difficulty` (`square`) cycles Easy/Medium/Hard and changes nothing
  else in the panel** (`cell-selection-difficulty-hard.png` against the
  `-t0`/`-t1s` pair) - only the bottom-bar label text changes
  (`"AI difficulty (Medium)"` -> `"(Hard)"`).

## Measured against PPSSPP, 2026-09-25: `left`/`right` on `Grid Selection`

**Play of this build reported left/right dead on the first
campaign screen** - `oag_ui_screens::campaign::GridSelection::update` left `Left`/
`Right` entirely unbound, and bound `Down`/`Up` to a single-tile wrapping
step, both on the reasoning (struck above) that no left/right arrow image is
authored. PPSSPP v1.20.4 (SDL build), `pulse-psp-usa.chd`, Xvfb, the same
disc this build already reads, driven from the existing (non-fresh)
`~/.config/ppsspp/PSP/SAVEDATA/UCUS98612P0000` profile - `Gold medals 0/8`
on `grid0`, matching the 2026-09-14 session's own zero-medal reading for
that grid, so this is the same starting state, just not a first boot.
Fourteen frames captured with `import -window <id>` after moving the SDL
window onto Xvfb's own visible root (the window opens off-screen by
default under a bare Xvfb, no window manager to place it), one `press` at a
time, state read off the honey counter and the `Title` panel each time
(`docs/reverse-engineering/ppsspp-debugger.md`'s `Debugger.press`/
`state_name`). Not committed (`data/` is gitignored); reproducible with the
same recipe.

The walk, all from `grid0` (`"GRID 1"`, page `"1-4 / 16"`) unless noted:

1. `right` -> `"GRID 2"`, page unchanged (`index 0 -> 1`).
2. `right` x2 more -> `"GRID 4"`, page unchanged (`index 1 -> 3`, the
   page's own last slot).
3. `right` once more from `"GRID 4"` -> **stays on `"GRID 4"`**, `1-4 / 16`
   unchanged. Does not cross into `grid4`'s own `"GRID 5"` on the next page.
4. `left` x3 from `"GRID 4"` -> back to `"GRID 1"` (`index 3 -> 0`).
5. `left` once more from `"GRID 1"` -> **stays on `"GRID 1"`**. The deck's
   own first slot clamps the same way the page's own last slot does.
6. `down` x3 from `"GRID 1"` -> `"PHANTOM GRID 1"` (`grid12`, `"13-16 /
   16"`, the last page - `Grid12` is the first of the four grids whose
   idstring reads `"Phantom Grid N"` rather than `"Grid N"`, see the
   `Title` section above).
7. `down` once more from `"PHANTOM GRID 1"` -> **stays on `"PHANTOM GRID
   1"`**, `13-16 / 16` unchanged. Does not wrap to `"GRID 1"`.
8. `up` x4 from `"PHANTOM GRID 1"` -> `"GRID 1"` (`index 12 -> 0`, all in
   one page-sized step per press, landing exactly on the deck's own start).
9. `up` once more from `"GRID 1"` -> **stays on `"GRID 1"`**. Symmetric
   with (5)/(7): no direction on this screen wraps.
10. `right` once from `"GRID 1"` (-> `"GRID 2"`, `index 1`), then `down`
    once -> `"GRID 6"` (`grid5`, `index 5`), **not** `"GRID 5"` (`grid4`,
    `index 4`). A page turn keeps the pressed-in slot; it does not reset to
    the new page's own first tile.

So: `Down`/`Up` page by a full four-hex row and `Left`/`Right` step one tile
within the page (already measured 2026-09-14, restated here); **and, new
this pass: neither direction ever wraps**, both clamp at their own boundary
(the current page's own ends for `Left`/`Right`, the deck's own ends for
`Up`/`Down`), and a page turn preserves the slot pressed into rather than
resetting to the new page's own first tile. Confidence 90 - ten separate
presses in one session, each read digit-for-digit off the honey counter and
the `Title` panel, with the two boundary tests ((3)/(5)/(7)/(9)) each showing
the *identical* frame before and after the press, not merely "a plausible
neighbour" - a clamp reads as literally nothing moving, which a wrap could
not produce by coincidence.

`oag_ui_screens::campaign::GridSelection::page_step`/`tile_step`
(`crates/ui-screens/src/campaign/pointer.rs`) implement this; `GridSelection::update`
(`crates/ui-screens/src/campaign.rs`) binds `Down`/`Up`/`Left`/`Right` to them.
`GridSelection::step` (the old wrapping, single-tile method) is kept
unchanged and still used by HD/Fury's own one-tile-per-page flyer pager
(`GridSelection::step`'s own doc, and see "`Grid Selection` is not a hex
grid of tiers" below) - a new `per_page` field, `4` by default and
overridden to `1` at HD's own construction sites in `campaign_stage.rs`,
is what tells `page_step` which shape it is turning a page for, and
`page_step` itself delegates straight back to the old wrapping `step` when
`per_page` is `1`, so HD's own navigation is unchanged by this pass -
verified in code review, not re-measured, since HD's own campaign is a
different lane's own thread.

The up/down and left/right arrow **click** targets (`GridSelection::pointer`
in `crates/ui-screens/src/campaign/pointer.rs`) now call the same `page_step` the
pad's `Up`/`Down` does, so a mouse/touch player sees the identical clamped,
slot-preserving paging a pad player does - no click target exists for a
single-tile left/right step, since the four hexes are individually
clickable already and reach the same place in one tap.

### New: a scrolling tip ticker, not documented anywhere before this pass

Both `Grid Selection` and `Cell Selection` carry a **scrolling marquee of
one-line tips and stats** along the bottom, above the button row: `"Why don't
you try out the Speed Lap events?"`, `"You've listened to a total of 1
songs"`, `"Throughout the game you've travelled a total of 0.00 km"`, `"You
haven't raced in a single Zone mode event yet - why not?"`. This build draws
an empty bar in the same position (`ours-grid-select.png`,
`ours-cell-select.png`) - not a difference this pass's captures previously
knew to look for, since no earlier capture of either screen exists. Not
traced to a widget name or a string table this pass; flagged in
[Open](#open) below for whoever picks up the ticker.

### Grid-tier locking is not cosmetic in the original

Paging to `"GRID 2"` (`grid1`, `Locked="true"`, page `1-4 / 16` via `right`)
and pressing `Confirm` **does nothing** -
`grid-selection-confirm-on-locked-grid-inert.png` is pixel-identical to
`grid-selection-grid2-locked-selected.png` taken immediately before it, and
the state name stays `Grid Selection`. This build's own "Grid tiers are not
locked" section documents *drawing* every tier open as a deliberate choice,
not a measurement - this is the measurement that choice was waiting on, and
it says the original gates entry on `Locked`/points, not just the lock glyph.
**Not breakpoint-verified** (no execution breakpoint was armed on
`GridSelection`'s own confirm handler this pass - out of scope, since the
assignment's five priority breakpoints are all `CellSelection`'s); confidence
70 on "confirm is gated" from the behavioural evidence alone, capped below
the runtime-trace band for exactly that reason. Left open for whoever picks
up the grid-tier locking thread next, not implemented here.

### A cell's detail panel: `Best`/`Target` looks mutually exclusive, not additive

The `Race` cell's panel (`cell-selection-grid0-default-cell.png`) shows
`Points 0/3` then `Best None` and no `Target` rows. The `Time Trial` cell's
panel (`cell-selection-grid0-time-trial-cell.png`) shows `Points 0/3` then
three `Target` rows (gold/silver/bronze, each with its own coloured hex
swatch) and **no `Best` row at all** - not `Best` alongside the targets, not
`Best` blanked to nothing in the same position, just absent. `race-campaign.md`
reads `Line7` (`Best`/medal) as shown "always" and `Target0..2` as shown only
for the four modes that need one, which this contradicts unless the two
share screen space the same way `Line5`/`Line8` are already documented to
(`Cell_SavedRecord`'s "same offset" swap idiom). Confidence 65 - one cell of
each shape, not a census, but a clean and repeatable behavioural
observation.

**Target times are formatted with periods, not a colon**: `"1.55.00"` /
`"1.58.00"` / `"2.03.00"` for `grid0_3_2`'s gold/silver/bronze
(`11500`/`11800`/`12300` centiseconds - 115.00 s, 118.00 s, 123.00 s exactly),
not `"1:55.00"`. `race-campaign.md`'s own reading names the format
`"M:SS.CC"`; the separator is measured wrong there. Confidence 95 - direct,
legible digits on screen matching the authored centisecond values to the
centisecond.

### The 8-cell hex layout is a diamond, not a static full-page grid, but all 8 do show

`cell-selection-grid0-default-cell.png` shows all 8 of `grid0`'s cells at
once (2+3+1+2 in a diamond: two locked corners, a row of
locked-selected-locked through the middle, one unlocked-unselected cell
below centre, two more locked corners at the bottom) - not fewer, and not
panned. This build's `ours-cell-select.png` also shows all 8, in a two-column
zigzag rather than a diamond. **Both show every authored cell**, so this is
a layout-shape difference, not a windowing/panning one as first suspected
mid-capture - struck here rather than left as a live misreading. The
exact per-cell pixel positions were not measured to sub-pixel precision this
pass (no widget dump against this specific screen was taken, unlike
`Grid Selection`'s table above, which is measured off the XML directly); the
diamond shape is a visual read of the capture, confidence 70.

### After a campaign race, measured

**Played `grid0_3_2` (`Time Trial`, `16_Track`/`Talon's Junction White`,
Venom, 3 laps, targets gold `1.55.00`/silver `1.58.00`/bronze `2.03.00`) to
completion in PPSSPP**, confirmed through `Team Selection` and flown three
laps with `scripts/psp-autopilot.py` against a freshly generated
`oag-trace track` spline (none existed in the repo for either candidate
track before this pass). **Not `grid0_2_1`** (the `Race` cell this session's
own assignment first proposed, on the reasoning that a position-based medal
is easier to earn than a time target): confirmed *locked* in this same
session (see `race-campaign.md`'s "Runtime-verified 2026-09-14
(deliverable 1)" - `grid0_2_1` carries no `Locked` attribute at all in
`grid_00.xml`, defaults locked, and its confirm never reached
`CellSelection_CommitSelection`). `grid0_3_1` (`Race`, `03_Track`/Moa
Therma White, the other `Locked="false"` cell) was also available but not
used: `psp-autopilot.py` follows one fixed craft address with no per-craft
filter (see `ppsspp-debugger.md`'s "a race updates every craft from the
same function"), and an 8-craft `Race` was judged too likely to produce a
garbled capture within this pass's time budget. `grid0_3_2` was chosen as
the reliable, already-proven case; a slow or medal-less finish was
explicitly acceptable going in.

**Result: no medal, an honest miss.** `3` laps in `3.11.76` total
(`1.32.49` / `0.49.34` / `0.49.93`, the first lap slow from the autopilot's
own startup/aim-acquisition cost, the next two close to the reference
capture's own `~52 s`/lap pace) against a bronze target of `2.03.00` -
comfortably over. Frames (`data/reference/psp-campaign-screens/`,
gitignored):

- `ingame-start.png` - the in-race HUD at the green light: `Lap 1/3`, `GO`
  banner, `Best 0.00.00`/`Current 0.10.7` corner clock, energy bar.
  **No medal-target indicator anywhere on this frame** - consistent with
  `race-campaign.md`'s own "the in-race HUD's medal tier is a separate,
  still-unread value" open item, though this is one frame at race start,
  not a full-race capture, so "never shown at all" is not established here,
  only "not shown at the green light." Confidence 60 on the negative
  (a HUD element could still appear once the cell's own targets need a
  passing reference, e.g. a ghost/split - not checked this pass).
- `results-01.png` - **`EndRace Results`**, a new state name not
  previously documented: `RESULTS` / `TIME TRIAL COMPLETE!`, a four-row
  table (`Lap`/`Time`/a pennant-icon column reading `6`/`9`/`10`, total
  `25`) with the per-lap and total times above. The pennant column's
  meaning was not identified this pass (not a lap count, not a position -
  candidates left for whoever picks this screen up next).
- `results-02.png` - **`EndRace Rewards`**, also new: a `REWARDS` header,
  an explicit **`"No medal awarded"`** row with a hexagonal dash glyph (the
  authored "no medal" icon, distinct from a gold/silver/bronze hex), and
  `Assegai Loyalty: 90 Points` / `Total loyalty: 90` with a filled bar.
  Confirms a loyalty counter is written even on a run that earns no medal
  and no campaign points - loyalty and medal are separate rewards, not one
  gated on the other.
- `results-03.png` - **`EndRace Menu`**, also new: `RETURN TO GRID` /
  `RACE AGAIN` / `VIEW RESULTS AGAIN` / `SAVE GHOST` / `DELETE DATA`, and
  below the ship render, `NO GHOST TIME FOUND` / `NEW GHOST RECORD:
  0.49.34` - the best of the three laps just driven, not the total.
  `RETURN TO GRID` is the default cursor position, confirming the campaign
  flow returns to the hex screens rather than the front end's `Racebox`
  menu tree a custom race would return to.

**What changed on `Cell Selection` and `Grid Selection` after returning**
(`back-to-cellselect-postrace.png`, `gridselect-postrace.png`):

- **`grid0_3_2`'s own detail panel gained a `Campaign record` row reading
  `3.11.76`**, positioned above `Points 0/3` - a row this same cell's panel
  did not show before the race (`cellselect-grid0_3_2.png`, captured
  earlier this pass, shows only `Points`/`Target0..2`, no record row at
  all: `Cell_SavedRecord` has nothing to format before a first attempt).
  This refines `race-campaign.md`'s `CellSelection_PopulateDetail` table:
  the row it names `Best` (`Line7`, the *medal*) is not what a `Time Trial`
  cell shows on a medal-less run - `Campaign record` (`Line8`,
  `Cell_SavedRecord`'s own time) is what appears instead, once a
  record exists, corroborating the existing table's own "`Line5`/`Line8`
  share one offset with `Line7`" reading from a live, positive case rather
  than an absence.
- **`Points` stayed `0/3`, and no lock glyph moved anywhere on the
  hex** - all six previously-locked `grid0` cells are still locked, exactly
  matching a zero-medal, zero-points outcome under both the cell rule
  (`Cell_BestMedal(cell) == 0xff`, still true - no medal was ever earned)
  and the neighbour-fade rule (no adjacent cell gained a medal either).
- **`Grid Selection`'s `GRID 1` tier panel is byte-for-byte unchanged**:
  `Gold medals 0/8`, `Total points 000/024`, `Points needed 012` - the same
  three numbers this pass's own earlier capture read before the race. A
  medal-less run banks nothing towards `RequiredPoints`, as
  `Grid_PointsEarned`'s own definition (`sum of Cell_MedalPoints`, `0` when
  no medal) already predicts.
- **`DAT_08b30ffc` (the campaign cell pointer) is unchanged across the
  entire round trip**: read directly before the race (`0x08f61490`) and
  again after returning to `Cell Selection` (`0x08f61490`, identical) -
  the same value the 2026-09-14 launch-trace pass recorded for this exact
  cell on an earlier boot of the same disc, which is corroboration that
  `PI_Cell` records sit at fixed, parse-time addresses rather than
  per-session heap ones (the grid/cell table is built once at load and
  never reallocated). Not cleared by `Race End Photo` -> results ->
  `EndRace Menu` -> `Return to Grid`, so a reimplementation's own
  equivalent state does not need to null this out on the way back to the
  hex, only on actually leaving `Cell Selection` for a different one (or
  leaving the campaign entirely) if it does at all - not itself confirmed
  either way this pass.
- **The profile's gold/silver/bronze counters (`+0x160`/`+0x164`/`+0x168`)
  were not read.** No global "current profile" pointer is documented
  anywhere in `docs/ghidra/functions/psp-pulse-usa/*.md`, and finding one
  needs the Ghidra bridge (not held this pass, PPSSPP-only per this
  session's lane). Left as a genuine gap rather than skipped silently:
  the `EndRace Rewards` screen's own loyalty counter is the closest
  substitute this pass could read, and it is a per-ship value, not the
  profile-wide medal tally `race-campaign.md` describes.

## Wipeout HD/Fury: the same two screen names, off a different file, 2026-09-14

**Draws, off the real disc, both screens.** HD authors `Grid Selection`/`Cell
Selection` too, but in `Data\Plugins\Frontend\Gui\CellMode_Definition.xml`
([`oag_hd::campaign::SCREEN_ENTRY`](../../crates/hd/src/campaign.rs)) rather
than Pulse's `Data\Plugins\PI001\GUI\CellMode_Definition.xml`, at 1920x1080
rather than the PSP's 480x272, and `Grid Selection` **nests** `Cell
Selection` inside it in the XML rather than sitting beside it as a sibling.
`oag_ui::screen::Screens::collect` already flattens a nested `<Screen>` into
its own entry regardless of depth, so
[`oag_ui_screens::campaign::Layout::read_authored`](../../crates/ui-screens/src/campaign.rs)
reaches both by the same two names unmodified - the discriminating question
this thread opened with ("does `FlyerSelection` combine what Pulse splits
into two?") turned out to be no: read whole, the file is the same two-screen shape, just
authored differently inside each screen. Implemented in
[`oag_ui_screens::campaign::hd`](../../crates/ui-screens/src/campaign/hd.rs), wired through
`oag_game::campaign::load` (title-dispatched to a Wipeout HD/Fury branch the
same way the rest of this build picks a title's tables),
`crate::app::campaign_stage::CampaignStage::is_hd`/`circuit_names`/
`cell_grid_summary`, and a draw/pointer dispatch in `crate::app::menu_stage`/
`crate::app::session::pointer`. **The confirm/launch path is untouched** -
`Screen::Grid`/`Screen::Cell` and `oag_ui_screens::campaign::Event` are shared
between the two titles, so `session::campaign::handle_campaign`/
`launch_campaign_cell` need no HD arm of their own; an HD cell launches
through the identical code Pulse's already does. Captured headlessly with
`--menu-page grid-select`/`cell-select --size 1920x1080` against
`hdfury-ps3-eu-dec.iso` (German, this machine's settings language) - kept at
`/tmp/oag-drive/hd-campaign-grid-screen.md`'s own paths, not committed (game
content).

### `Grid Selection` is not a hex grid of tiers - it is a flyer pager

HD's own `<Screen type="FlyerSelection" name="Grid Selection">` pages **one**
tier at a time through `Flyer Left Arrow`/`Flyer Right Arrow` beside a 3-D
flyer model, not Pulse's four-hexes-per-page `GridController`. There is no
lock glyph per tile either - one `Flyer Pad Lock` overlays the whole flyer,
gated the same three-term way Pulse's own tile lock is
(`GridSelection::selected_is_locked`), reused unchanged and labelled
**"assumed to transfer to HD, unmeasured"** on the exact glyph, the same
qualifier `crate::campaign` module doc already carries for `Cell
Selection`'s own lock rule. `oag_ui_screens::campaign::GridSelection`'s model is
reused as-is - one flat `index`, `step`, `selected_is_locked` - since a
one-tier-at-a-time pager is exactly that shape; only the *draw* differs
(`hd_grid_draw_list`, not `draw::grid_draw_list`).

Measured off the widget names and the panel's own numbers:

| Thing | HD widget | Reads |
| --- | --- | --- |
| page counter | `EventNum`/`GridNum` | `"Event {:02}/{:02}"`, 1-based - the literal template both widgets author |
| points achieved | `Medals Title` (`RC_POINTSACH`) / `Points` | a bare number, `0` on a fresh profile. **Corrected 2026-09-30**: this row said `Grid_CountMedalsAtLeast`/`Grid_CellCount`, `"00/06"` - read off the XML's own placeholder shape, not a frame. Every settled RPCS3 frame of an unlocked tier reads a bare `0`. This build draws `points_earned`; the widget is named `Medals Title` and a fresh profile reads `0` under either, so which of the two it is stays unmeasured |
| points available | `Points Title` (`RC_TOTPOINTSAV`) / `TotPoints` | a bare `max_points`: `18` on `grid0`, `21` on Fury's `grid8` (RPCS3), no `000/` prefix |
| unlock reason | `Required`/`Required Previous` | two texts for two distinct lock reasons - see below |
| flyer lock | `Flyer Pad Lock` | gated on `selected_is_locked()` |

**`Required`/`Required Previous` are the unlock box's two texts, and since
2026-09-30 which one shows is measured, not chosen** - on eight settled RPCS3
frames of a fresh profile: an **unlocked** tier (`grid0`) shows `Required`
(`RC_POINTSTOUNL`, `"%d MORE POINTS NEEDED TO UNLOCK:"`) over the **next**
grid's logo; a **locked** one shows `Required Previous` over the **previous**
grid's, with `RC_POINTS_NEEDED` (`"%d MORE POINTS NEEDED IN:"`, and
`RC_POINT_NEEDED`, `"1 MORE POINT NEEDED IN:"`, which the string table ships
beside it) - the widget's authored `string="more points needed from previous"`
is a placeholder the code overwrites. The figure is the **previous** tier's
`RequiredPoints` less what it earned (on `grid0`, its own): `10`, `10`, `13`,
`16`, `19`, `22`, `25`, `30` over `grid0`..`grid7`, which are exactly the
eight `RequiredPoints` read one tier back. A Fury frame on a profile with three
points reads `9` where a fresh one reads `12`, so the subtraction is real. A
locked tier also draws **no** `POINTS ACHIEVED`/`TOTAL POINTS AVAILABLE` and
neither bullet arrow. **Still chosen, not measured**: an unlocked tier whose
own requirement is already met, and the last tier, show no box (only the
fresh-profile frames exist); `RC_POINT_NEEDED` is selected for a figure of 1.
Pinned by `oag_ui_screens::campaign::hd::unlock::tests`.

**Drawn since 2026-09-30** - see "The flyer behind `Grid Selection`" below.
The earlier reading that the per-grid `flyerlogo` path was "the same literal
string on every grid with no per-grid attribute to pick a different one" was
wrong: the literal is a default, and the executable builds the real path from
each grid's own `FlyerName`.

### The flyer behind `Grid Selection`, 2026-09-30

**A "flyer" is a promotional card, not a craft**: a wordmark, a stripe, a ship
silhouette and sponsor marks on a flat rectangle, with a reflection under it on
RPCS3. Every grid has one, the base campaign's flat and Fury's built from
layers. Drawn by `oag_game::flyer`, through the mesh-in-menu seam below, for
**all sixteen grids**; Wipeout HD's `Grid Selection` only.

**The mechanism is one, and it already existed in part.** `oag_game::preview`
drew a circuit's outline ribbon and (on Pulse) a team's hull behind the race
box's two screens, but only from a PSP or PS2 `.vex`: HD's own race-setup
picker does **not** draw its `<Model name="ShipModel">` (`preview_meshes` is
`false`, `oag_ui_screens::picker::hd` reads the pose and stops). Two changes made it
general, and `ShipModel` is unblocked by them but not wired:

- `preview::model` now reads a PS3 `.vex` + `.rcsmodel` pair, with every
  material and `.gtf` through the same `Archives` a race uses
  (`preview::model_named` also answers each texture slot's path);
- `Preview::draw_matrices` is `draw_mode3d`'s second half with the camera
  passed in, so a menu that owns a pose draws through the one pass.

**Layering.** `Preview` composites over a finished frame, which would bury
`Flyer Pad Lock`. `oag_game::flyer::render_list` splits the screen's draw list
at its backdrop: backdrop, then the card, then chrome and widgets. Live and
`--menu-page` share it. Headless check: `--menu-page grid-select-hd@3
--screenshot out.png --size 1920x1080 --no-audio` (base HD tier 3;
`grid-select@N` is Fury's tier `N`).

#### What the disc authors

| What | Value | Confidence |
| --- | --- | --- |
| widget | `<Flyer name="FlyerModel">`, top level (a sibling of the screens), `OriginX/Y` `960`/`540`, `nearZ` `1`, `farZ` `1000`, `obeySafeZone` `true`, `x` `80`, `y` `-33.3`, `z` `-200`, `RotX` `0`, `RotY` `1.5`, `RotationCentreOffsetX` `-60`, no `orthoScale` (the two `Campaign Selection` flyers carry `0.75` and `RotY` `0.6f`/`-0.6f`) | 95 |
| which model | the widget's `Src` is always `Data\FE\Flyers\00_flyer.vex`, a 1.6 KB placeholder (`cardShape`, `card_reflectShape`, two dummy textures the runtime swaps for the flyer's picture). The executable carries `Data/FE/Flyers/%s/`, `%sflyer.vex`, `%sflyer_Back.vex` and `Data\FE\Flyers\%s\Logo.gtf`, and every grid authors `FlyerName="01_uplift"` and so on: that is the `%s`. The class is `Flyer_Item` (`Flyer_Item.cpp`), a `Model_Item` (`Model_Item.cpp`); its loader `0x001a2ba8` formats the two paths and stores the front and back models at `+0x224`/`+0x228` | 85 (the formatting call site is read, the loop through it is not) |
| the flyer's own camera | every `flyer.vex` carries a `Transform` `camera1` parenting a `Camera` `cameraShape1` (`oag_vex::camera`): a translation `(0, 0, z)` with `z` `92.4957` on the eight base grids and `12.0` on Fury's eight and on both campaign cards. `Flyer_Item`'s loader also stores the camera node at `+0x22c`/`+0x230`, and its render function (`0x001a2510`) puts that node's matrix in the view stack. The `Camera` payload's `+0x1c` word is the card's aspect ratio to four digits (`1.5380` base, `1.5389` Fury, `1.0833` campaign) | 90 |
| the widget's field of view | `Flyer_Item`'s render function `0x001a2510` builds a perspective matrix from `tanf(0.5)` (a literal at `0x008acf4c`, the half angle) and the aspect global `1.7778`: a vertical field of view of **1.0 rad**. A planar fit of four base frames with the focal length left free lands on 0.90 to 1.03 rad independently. `Model_Item`'s own render function (`0x001d35e8`) takes `tanf(field * scale)` from a widget field instead | 90 |
| materials | the base campaign's are `basicnonalpha` (`TEX` then `MOV`, alpha 0, opaque), `basicalpha` and `scrollingalpha` (colour from a swatch `.gtf`, alpha from an elements atlas's red channel times a parameter): unlit. **Fury's are `simpletexture`, `simpletextureandtexturealpha` and `simpletextureandtexturealphauvoffsetscale`**, which compute `(constantAmbientColour + saturate(N.L) * directionalLight0Colour) * texture`, the light direction and both colours patched by name hash (`0x02df31e5`, `0x2dba643d`, `0x81db67ea`) | 90 (`ps3-microcode.py fp-file`) |
| loop | `Flyer_Item`'s constructor (`0x001a2060`) holds `6.0` at `+0x234` and `3.0` at `+0x238`, and the render function wraps a time past `6.0` back by `3.0`: the card loops over `[3, 6)`. Each node keeps its own `LoopEnd` (`6.0` on the base cards, `4.0` on Fury's) | 80 |
| animation | 33 `Anim Transform` nodes on `01_uplift`, 34 on `09_blitzed`; elements grow in (scale keys from 0.05) and slide to poses that overhang the frame | 90 |

Addresses are read in Ghidra (`/hdfury/EBOOT-ps3-hdfury-eu.elf`) and **not
renamed**: none has a `names.tsv` row.

#### What a card is: the flyer's camera image on a flat rectangle

**The card is flat, and the flyer scene is flattened through its own camera
before it is turned on the screen.** Four things in the settled RPCS3 frames
say so, and a fifth is that it reproduces them:

1. **Every frame starts at the same column.** Whatever the card is made of,
   on all fourteen settled frames, base campaign and Fury alike, the card's
   left edge is at raw pixel 742 to 746 (the dark `07_dropzone` needs a lower
   brightness threshold to read the same), which is authored 748 to 752. The
   stripes are cut mid-hatch there and the reflection under the card starts
   at it too, on flyers whose geometry has nothing else in common.
2. **The elements that overhang a flyer's frame are not there.** One node's
   last key puts a bar 90 units left of a base card and another a strip 160
   to its right; a Fury card's dark layers and its parked glitch panel sit
   outside its frame. RPCS3 shows a clean rectangle on all sixteen.
3. **Layers show no parallax.** A Fury card's wordmark is 8 units nearer the
   camera than its frame. Turned by the settled yaw as a 3-D stack it would
   slide 2 units sideways against the frame; measured on `impact`, the
   wordmark starts 82 px from the frame's edge in RPCS3, 80 px in a flat warp
   of the head-on image and 68 px in the fitted 3-D stack (two-thirds-scale
   comparison crops).
4. **The camera's image is the card.** The camera's `+0x1c` word is the
   card's aspect to four digits, and `hd_campaign`'s background is 22.2 by
   20.4 units at 32 from its camera, which at the window found below is
   exactly the picture's height.
5. **A flat card reproduces it.** One pose for all sixteen (below) puts the
   card's left edge at authored column 747, where the frames put it (750), and
   fits six frames at a mean correlation of 0.91.

So `oag_game::flyer::clip::flatten` puts every vertex where its own camera
sees it (`u = x / -z / window_tan * card_height / 2`), `clip::clip` cuts the
result to the card's rectangle, and the card stands in front of the widget's
camera at a pose. Every layer of a flyer is a quad at one depth, parallel to
the picture, so the flattening is affine per triangle and texture coordinates
need no correction. The nodes are posed first, at one moment
(`clip::bake`).

#### What is chosen, not measured

No confidence score: each was fitted to settled RPCS3 frames of `Grid
Selection` (base tiers 0, 1, 4, 5 and Fury tiers 0, 1; `1600x1200` raw, mapped
to the authored grid by the padlock's own bounding box, `0.94` and offset
`(39, 28.6)`), by warping the head-on render of the card's own camera image
onto the frame and maximising the correlation of blurred redness (Fury) or
luminance (base), inside the padlock's and the left column's exclusions.

| What | Value | Fitted |
| --- | --- | --- |
| pose (`GRID_POSE`) | yaw `-0.289`, centre `22.0` units right and `111.1` in front of the widget's camera, none up; in card units, one pose for all sixteen | four starts converge on yaw `-0.288..-0.298`, `tx 21.96..21.99`, `dist 111.3..111.6` |
| card height (`CARD_HEIGHT`) | 66.6 units, its width the camera's `+0x1c` times that (102.4) | the placeholder's `cardShape` spans 102.4 by 66.6 |
| window (`HD_WINDOW`, `FURY_WINDOW`) | tangent of half the vertical field of view the card shows of its camera's image: `0.346` on the base grids, `0.321` on Fury's and on the two `Campaign Selection` cards | fitted; the camera's `+0x20` word moves with the first two (`0x4f15`, `0x4a2c`; proportionality gives `0.344`, `0.323`) and **not** with the campaign cards' (`0x3621` would give `0.236`, where `hd_campaign`'s own geometry says `0.319`), so it is not what sets them |
| moment (`SETTLED_SECONDS`) | 3.0 s | the widget's own loop start, `[3, 6)`: after the elements are in, before the glitch a Fury card flashes at `3.63..4.0` s of its four-second loop, and with `10_impact`'s ship silhouette assembled (at 2.5 s it is still in pieces); the base cards differ from their old "latest key" moment by about 1 percent of pixels |

The widget's own `x y z`, `RotY` and `RotationCentreOffsetX` are **read and
not applied**: `RotY="1.5"` read as radians is an 86 degree turn, which is
what RPCS3 shows mid-transition, and the native code that settles it
(`Model_Item`'s update, `0x001d3f08`, reads `x y z` at `+0xac..+0xb4`, three
rotations at `+0xb8..+0xc0` and the pivot at `+0xc4`) is AltiVec-heavy and
unread. Trying them as start values needs that function.

**The window differs by 8 percent between the base grids and Fury's.** The base
camera frames the artwork (on `04_vertigo` the elements run to `+-48` units and
the window is `+-48.9` wide at the picture's own depth) and Fury's frames its
background plane exactly (`0.321` against `0.319` from geometry). The
proportionality with the camera's `+0x20` word that two points suggested fails
on the campaign cards, so the two windows are constants per campaign.

#### The shell: `00_flyer.vex` is the card, not a stand-in

The widget's `Src` is drawn by `Flyer_Item` as the card itself: `cardShape` (a
102.4 by 66.6 rectangle with a chamfered top-left corner and a few notches
along its left and right edges, 6,783.6 of the rectangle's 6,819.8 square
units, at `y` `0` to `66.6`) and `card_reflectShape` (`y` `-33.3` to `0`, the
lower half mirrored, its vertex alpha `0x4c` at the card's bottom edge, `0x26`
a third of the way down and `0` at the bottom). `oag_game::flyer::shell` reads
both: the front face's twenty-five triangles cut the flattened picture to the
card's outline (`clip::clip_to_shape`), and `clip::reflect` adds the mirrored
copy, alpha-blended and faded by the recovered alpha. The layout of the inline
chunks they sit in is on `docs/formats/rcsmodel.md`. The earlier lane's "two
chunks read at stride 0" was one of three surfaces: the scene builder already
drew `cardShape`'s front face (114 vertices) and the reflection; the 26-vertex
back face is the one with no recoverable stride.

#### Not drawn, and said so

- **The card's body colour.** The shell's front face is textured with
  `flyer_dummy_front.gtf`, a 128 by 128 green debug picture the runtime swaps
  for the flyer's picture (`flyer_dummy_` is a format string in the executable);
  ours draws no body under a card, so a flyer whose artwork does not cover its
  face shows black there where RPCS3 shows the mid-transition grey.
- ~~**The glow around the card and the bloom on Fury's reds.**~~ Drawn on the Fury style since 2026-11-18
  (`hd-menu-cell`): the card goes through the backdrop's bloom chain, whose exposure and bloom they are
  (`docs/ghidra/functions/ps3-hdfury-eu/front-end-model-lighting.md`, "The flyer card is drawn before the
  resolve").
- **The light on Fury's cards.** Its materials are lit (above) and the three
  parameters are written by code nobody has found: their names sit in a table
  at `0x007b3658`/`0x007b36b8`/`0x007b36e0` whose only reference is another
  table, and the front end loads no circuit settings file. Drawn unlit
  (`lit = 0`), the ship silhouette on `10_impact` is flat white where RPCS3
  shades its facets.
- **The effects a Fury card plays over itself**, hidden by texture name
  (`UNREAD_EFFECTS`: `loops`, `flashes`, `noise_bar`, `failscreen`,
  `crash_screen`): a glitch panel with noise bars, rings and flashes, each a
  quad whose UV offset and scale or alpha a native parameter animates. Drawn
  at rest they came out as solid white discs, white bars and a brown static
  panel where RPCS3 shows nothing at three different moments.
- The flip to `flyer_back.vex` (its camera is 97.15 from the card on
  `01_uplift`, not 92.5), the elements animating in on a page change, the
  idle loop, and the tier change's card swing.
- `Campaign Selection`'s two cards draw through this path since the same day -
  see "The two cards".

Fury's cards were "not drawn" until 2026-09-30 on the reading that they were
"a lit box at a third of the scale": they are layered scenes framed from 12
units where the base cards' are framed from 92.5, and once each is seen through
its own camera the two families share one card.

**Omega: Fury's cards draw (2026-10-27, `omega-fury-cell`).** `load_omega` now reads `Grid Selection Fury`
off Omega's own `CellMode_Definition.xml` and the same flyer cards, logos and emblems `load_hd` does, through
the helpers both share (`load_flyers`, `push_card_art`; Omega's reader falls back to the `.gnf` beside each
`.gtf` path). Omega's 16 parsed grids split exactly as HD's (`grid0`..`grid7` `Campaign="HD"`, `grid8`..`grid15`
`Campaign="Fury"`, `09_Blitzed` first; grids 16 to 18 carry no `RequiredPoints` and are skipped, and they come
last, which is why `FURY_GRID_RANGE` 8..16 still holds), so `--menu-page cell-select`/`grid-select` land on
Fury's first grid. The PS4 flyer models go through `oag_game::preview::psp2_scene::model_named` (the PS4
`.rcsmodel` joined to its `.vex`, as the selection screens do); `Flyers::load` was scoped there on purpose, so
no other caller changed. Fury's card texels take gain `Campaign::fury_card_gain` 1.0, not HD's 2.0
(**fitted** off one shadPS4 frame: red field 0x40 against 0x80 at 2.0).
Pairs (`omega/menu-cell-select`, `omega/menu-grid-select`; mean grey / RMSE / edge NCC): cell 129.0 / 0.658 /
0.10 to 13.4 / 0.191 / 0.33; grid 55.0 / 0.397 / 0.27 to 40.9 / 0.333 / 0.25. HD's pairs unchanged (16.7, 15.0).
**Shell, art and track name (2026-10-27, `omega-flyer-shell`).** Four things were wrong, all PS4-side:

1. **The shell**: `flyer::shell` read `00_flyer.rcsmodel` through the PS3 chunk reader (`version 0xedad5cca`) and every card was a
   plain rectangle with no reflection. It now branches on the container (`Shell::load_psp2`): the PS4 file's mesh objects
   `cardShape` (front face `z > 0`: 25 triangles, 102.4 by 66.6 units, as HD's) and `card_reflectShape`, and the fade from the
   reflection's `VertexColour1` alpha (`0x4c` at the card's edge, `0x26`, `0`; `oag_rcs::rcsmodel::psp2::SubMesh::colours`, read
   through the record's own declaration, type nibble 11; confidence 90, identical to HD's chunk values). Chamfered corner, notches
   and the fading reflection draw. Pinned by `omega_cards_take_the_ps4_shell`.
2. **The white boxes (hexagon logo on the grid, arrows and sponsors strip)**: not a missing second texture. `simpletextureandtexturealpha`
   binds one sampler (`Texture1`, `0x3bdc0403`; the material file's strings name only that) and the alpha is that texture's own
   (`blitzed_grid.gnf` is white with the hexagons in its alpha, mean alpha 24). The PS4 build leaves a vertex's coverage channel at
   `0`, which `shade.wesl` reads as the **red** channel (`slots::alpha_channel`; `slots::DEFAULT` is channel 3), so a white texture
   drew a solid white box. Found by tinting the texture's colour: red turned the box solid red, blue made the arrows vanish. Fixed for
   the flyer cards only (`psp2_scene::alpha_from_the_picture`); the circuits' and hulls' blended and alpha-tested PS4 draws keep
   channel 0 until measured - **a lead**, not changed here: every PS4 model whose coverage is a texture's alpha currently reads
   its red channel (open as a census lead in the front-end handover thread on the menu pairs).
3. **The cell's wordmark and edge stripes**: the back (`flyer_Back.vex`) is the base campaign's `basicalpha` and `scrollingalpha`. HD
   binds them swatch first, elements atlas second, alpha from the atlas's red channel, unlit (`slots` `0xc4`; probed on
   `09_Blitzed`). Omega ships the same material names and textures with the samplers listed the other way round
   (atlas hash `0xa8262b61`, picture the other), so the build's pick (first in address order, the atlas) drew a white strip with dark
   blocks. `psp2_scene::coverage_from_the_atlas` takes HD's binding for those two names (**inherited from HD by material name, not
   measured on PS4**; the `scrollingalpha` scroll parameter is not played, as on HD's path). Pinned by
   `omega_card_materials_read_their_coverage_channels`.
4. **The TRACK row**: Omega's `entries.xml` names `17_TRACK`/`18_TRACK` (and the Zone and 2048 circuits) but not the other
   `NN_Track` ids, so `CircuitNames::choose` (one copy must name all 38) leaves the list empty and the row showed the id. The cell
   now falls back to the served table, case folded, per id (`hd_track_line`; HD resolves through `CircuitNames` first and is
   unchanged). `Track Select` still lists ids on Omega (a separate lead: a partial name list there would mix names and ids).

Pairs (mean grey / RMSE / edge NCC): `omega/menu-cell-select` 13.4 / 0.191 / 0.33 to **12.7 / 0.185 / 0.35**;
`omega/menu-grid-select` 40.9 / 0.333 / 0.25 to **42.9 / 0.333 / 0.21** - **worse by the number, better to the eye**: the card now draws
whole (hexagons, sponsors, translucent arrows, reflection), and the reflection and the correct art add contrast where the card sits in
the wrong place. HD's pairs are byte-identical (`hd/menu-cell-select` 16.7, `hd/menu-grid-select` 15.0). **What still differs on the
grid**: the card's pose and size. The original's card spans x 816-1628, y 150-700 of the 1920 by 1080 frame with the previous
and next grid arrows beside it; ours spans 747-1688, 200-880 (the same pose as ours on HD, `GRID_POSE`, a chosen pose not pinned to frames). The card
region is 83 per cent of the absolute grey error (mean error 81 inside, 11.7 in the left column, 19 in the header strip) and the
backdrop (ghost tower against blurred streaks) is the rest. The four claimed items could not reach the target 25 on their own: the
white box was 0.5 per cent of the frame. On the cell: `CHOOSE RACE` and `12 MORE POINTS` draw dark where the original draws grey,
no white outline on the selected hex, and the `RECORDS` prompt is missing.
**Omega's grid card pose (2026-10-27, `omega-grid-card-pose`).** `Title.campaign.grid_card_pose` (`oag_title::campaign::CardPose`;
`None` everywhere but Omega, where `Flyers::grid_pose` stays `GRID_POSE`): yaw -0.25, centre `[29.0, 13.3, -129.0]`. **Measured off the
one shadPS4 frame and chosen, no confidence score, not read from data**: the original's card edges are x 816 and 1627, top edge from
y 224 (left, extrapolated past the chamfer) to 151 (right), bottom from 675 to 702; the two edge heights (451 and 551 px) give the
two edges' depths 146 and 119.5 units at `FOV_Y` 1.0, and both edges agree on a centre 13.5 units above the axis; the yaw and
distance were then tuned over three renders (-0.23/-0.25/-0.27: mean grey 16.7/16.4/16.8). Omega's own `<Flyer>` widget numbers were not
compared with HD's (the XML is not extracted here), and the executable's pose code is the same unread native code as HD's
(`Flyer_Item`), so the address is still unknown. The pointer target follows (`card_rect` projects `Show::pose`). Pair
`omega/menu-grid-select` mean grey **42.88 to 16.40**, RMSE 0.333 to 0.165, edge 0.21 to 0.26; `omega/menu-cell-select` 12.68 unchanged;
HD's two pairs byte-identical. Pinned by `omegas_campaign_carries_fury_s_layout_and_every_card` (card rectangle within 25 px of the
frame's). Still differs: backdrop (ghost tower against blurred streaks), left text block (mixed-case `Event 01/08`), `impact` box's dotted frame.
Lineage, 2048's Fury DLC: **checked, differs**: `00_flyer.rcsmodel`, `09_Blitzed/flyer*.rcsmodel` and the Blitzed textures are
absent from the 2048 base and patch sources of both regions (`oag_2048::open`; the two DLC packs were not opened separately),
and the Vita path never reads `SubMesh::colours` (its own declaration is PS4-only). The coverage-channel default of point 2 lives in
the psp2 builder both containers share, so it applies to Vita models too: **checked, applies, not wired** (2048 draws no flyer
cards; the census of its alpha-tested and blended draws is the lead in the front-end thread). The slot guard of point 3 was run
over all 16 grids' fronts and backs (`omega_card_materials_read_their_coverage_channels`): it never skipped.
The base campaign's own cards on Omega (`--menu-page cell-select-hd`, `grid-select-hd`, the `01_Uplift` card) now draw their
wordmark, edge stripes and sponsors strip through the same two rules; read once, **not compared with an original frame**: a large
dark grey hull silhouette crosses the grid card, unverified against HD's own base card.
**`campaign-select` draws on Omega since 2026-11-05** (`omega-chooser`, "Omega: `Campaign Selection`" below); until then it refused
because the chooser lists three campaigns and `CampaignSelection` modelled HD's two.
HD's own base campaign on Omega (`cell-select-hd`) draws a grey card where the original's would sit and no
red: the red back is Fury's art. Lineage, 2048's Fury DLC: **checked, differs**. 2048 ships no `CellMode_Definition.xml` and no `FlyerSelection` screen
(its campaign is the touch map, `docs/formats/2048-frontend.md`); the screen shape here is Omega's own, which keeps HD's. Whether
the Vita DLC packs carry `Data/FE/Flyers/09_Blitzed/flyer_back.*` was not censused.
Fitted gain evidence: the grid card's red body reads 198 in ours and 197 in the shadPS4 frame (HD's 2.0 gave 255); the cell
field reads 0x40 in the frame (confidence 65, one card, same-pose samples were not available). `hide_effects` was
rendered off once, before the coverage-channel fix above: no white discs or bars appeared and the sponsors strip stayed missing (it was drawn with its alpha read from the red channel, see point 2). The live session (Omega RACE CAMPAIGN) now draws cards on every grid; **not walked live**.
`omegas_campaign_carries_fury_s_layout_and_every_card` (`omega_campaign_screens_ground_truth.rs`) fails if the layout read, the card
loader or the PS4 dispatch is dropped.

**The unlock box and points figures were corrected on the same frames**, see the
paragraphs under the screen's widget table above.

Evidence: RPCS3 frames a scratch directory, not kept
and `grid-fury-t0/t1-settled` (Xvfb `:91`, silent config, untrimmed, 1600 by
1200); ours a scratch directory, not kept and side by side
`cmp-m-*.png`; the joint fit
a throwaway script, not kept. Pinned on the disc by
`crates/game/tests/hd_flyer_ground_truth.rs` (all sixteen cards decode, each
authors its camera, the widget's values); the flattening and the pose's left
edge by `oag_game::flyer`'s unit tests. The pose, the window and the moment
are chosen and are not pinned to the frames.

### `Cell Selection` is the same 32-slot staggered hex grid Pulse's is

`GridController name="Grid" OffsetX="170" OffsetY="230"`, `MaxX="7"
MaxY="5"` - the identical bounding shape and widget-name scheme
(`{Bg,Outline,Lock,Medal}_{x}_{y}`) Pulse's own `Cell Selection` authors,
just with a fourth layer (`Bg_x_y`, `Hexagon_HD_OUTLINE.mip`/`.gtf` - see
below) under Pulse's three. `oag_ui_screens::campaign::CellSelection` and
[`hex_rect`](../../crates/ui-screens/src/campaign.rs) (which already searches for a
"Medal_" or "Outline_" widget, both of which HD authors) are reused
unchanged; `Bg_x_y`/`Outline_x_y` both draw for every occupied slot the same
way Pulse's single `Outline_x_y` does, `Lock_x_y`/`Medal_x_y` gated the same
way. Confirmed by the capture: the hex grid, its padlocks and the selected
hex's medal-colour gate all draw correctly.

**The detail column and the target row are the same shape as Pulse's
`Line1`..`Line8`, spelled with real names instead of numbers** - `Event`/
`Track`/`Speed Class`/`Weapons` (each in its own `*Emblem` container) and
`RC Laps`/`Record`/`Points`/`Best` (a plain column, `RightColumnText`), plus
`Target0`..`2` under a `Target Title`, exactly matching Pulse's own naming
and gating (`targets_visible`/`weapons_visible`, the identical mode sets).
Unlike Pulse's screen, HD's own column shows the target row **and**
`RC Laps`/`Record`/`Points`/`Best` simultaneously, at non-overlapping
offsets - no `Line7`/`Target` mutual-exclusion swap idiom is needed here,
since nothing shares a position.

| Widget | Source | Notes |
| --- | --- | --- |
| `Event` | `crate::campaign::draw::cell_title` (reused) | the localised mode name |
| `Track` | [`hd_track_line`](../../crates/ui-screens/src/campaign/hd.rs) | through `oag_ui::language::CircuitNames`, not `strings.get_or_id` directly - see below |
| `Speed Class` | `cell.class` | shown for every mode, not gated on Zone the way Pulse's `Line1` is - nothing shares its slot |
| `Weapons` | `FE_ON`/`FE_OFF` | Race/Head2Head/Tournament only, same gate as Pulse |
| `Target0..2` | `Cell::targets_for_difficulty(model.difficulty())` | the selected difficulty rung - see below |
| `RC Laps`/`Points`/`Best` | reused Pulse helpers (`laps_line`/`medal_line`) | identical formatting |
| `Record` | not drawn | `Cell_SavedRecord`, no saved record kept - same absence as Pulse's `Line5`/`Line8` |

**A track's display name goes through `CircuitNames`, which Pulse's own
`track_line` doc says it never needs.** This is the screen that fold was
for: HD's circuit name table is a different archive copy from its circuit
*list* (`docs/formats/hd-frontend.md`), so `strings.get_or_id(&cell.track)`
alone would show the wrong name on eight circuits. `hd_track_line` folds
through `CircuitNames::get`, falling back to `strings.get_or_id` and then
the raw id. It is **not** `oag_raceplay::catalogue::label`: that function
appends `FE_REVERSE` where a reversed circuit shares its forward twin's name,
which the original never does on HD (`docs/formats/hd-frontend.md`: the drawn
name never carries a direction, and Track Select here draws the bare name
plus a `ReverseIcon`), so a reversed Fury cell (`grid9`..`grid14` carry
dozens) reads `TALON'S JUNCTION`, not `TALON'S JUNCTION REVERSE` - checked
2026-09-29 by comparing `label` with the bare fold over every cell's track
ids. The live session (`session::campaign::open_campaign`) and the headless
`--menu-page cell-select` capture both pass `Shell::circuit_names` (the
capture passed `CircuitNames::default()` until 2026-09-29 and so drew the raw
`17_Track` where the disc names `TALON'S JUNCTION`).

**A three-rung difficulty toggle, `DifficultyButton` - new state, backed by
an existing function.** `oag_tables::race_campaign::Cell::targets_for_difficulty`
already existed (added alongside the schema itself); nothing there changed.
What is new: `CellSelection::difficulty`/`cycle_difficulty`, a `0..=2`
field defaulting to `1` (medium - the rung `gold`/`silver`/`bronze` already
mean on a cell with no `difficulty_targets`, so it is inert on every Pulse
cell) and a wrapping step, bound to `Square` on the pad (free on this
screen in this build) and to a click on `DifficultyButton`'s own text via
[`difficulty_button_rect`](../../crates/ui-screens/src/campaign/hd.rs) - **an
invented rect**, since the widget is a `Text` with no authored width or
height, sized generously around its baseline rather than measured off a
capture.

### The archive's `.mip` naming is dead; the real files are `.gtf`

`CellMode_Definition.xml` spells every hex texture `src="Data\FE\Images\Hexagon_HD_OUTLINE.mip"`
- the PSP-era extension [`oag_hd::frontend::names::MENU_STRIP_CURSOR`]'s own
doc already found for `cursor.mip` - but **no archive on this disc carries a
`.mip` by that stem**. Measured directly: `oag_assets::psarc::Archive::paths`
over all seven archives on `hdfury-ps3-eu-dec.iso` lists every one of the
five hex textures as `.gtf`, lower-cased (`data/fe/images/hexagon_hd_outline.gtf`
and siblings), never as `.mip`. `oag_assets::psarc`'s own path normalisation
folds case and backslashes for the read, but `oag_hud::sprite::Sheet::get`
keys its placements by an exact string match against a widget's own
`image.src` - so `oag_hd::campaign::HEX_TEXTURES` is `(widget src, archive
path)` pairs: read the `.gtf` off the archive, shelve the decoded blob under
the `.mip` spelling the widget actually asks for at draw time.
`OTHER_TEXTURES` (the bullet arrows, the padlock) needs no such pairing -
every one of those is already spelled `.gtf` on both sides.

### Two shared-parser gaps this pass found and fixed, verified as no-ops elsewhere

Both in `oag_ui::screen::Screens::collect_widgets`
(`crates/ui/src/screen.rs`), both found by a garbled or missing picture on
the real capture rather than by reading the parser cold, and both re-run
against the full `oag-ui` test suite (331 tests, up from 322, zero
regressions) to check neither changes anything Pulse/Pure/HD's *other*
screens already depended on:

1. **A `Text` authoring its own `OffsetX`/`OffsetY` directly, with no `x`/
   `y` and no wrapping `<Item>`, used to position only its *children* by
   that offset, not itself.** `Medals Title`/`Points Title`/`EPoints Title`
   are the only three widgets in either HD screen shaped this way - every
   other positioned label sits inside an `<Item OffsetY="...">` instead,
   which already worked. The bug was invisible until this screen: two
   labels landing at `(x, 0)` read as one garbled overlapping string at the
   top of the frame. Fixed by positioning a `Text` at `inner` (its own
   offset folded in) rather than `offset` - a no-op wherever a `Text`
   authors neither, which is every widget measured before this pass.
2. **An `Image` used as a positioned container for widgets of its own was
   silently dropped, children and all.** HD's detail column
   (`<Image name="Event Emblem" OffsetX="630" OffsetY="340">`, nesting a
   `Text`/`Image`/`Text` triple) is authored the same way Pulse's own
   `Item`/`LeftLayer` containers are, but `collect_widgets`'s `"image"` arm
   had no recursion into a widget's own children at all - unlike every
   other container tag (`"text"`, `"item"`, `"leftlayer"`,
   `"gridcontroller"`, `"viewport"`, `"animation"`, `"screen"`). The whole
   detail column (`Event`/`Track`/`Speed Class`/`Weapons`) was simply
   absent from the capture until this was fixed, not merely mispositioned.
   Fixed the same way `"text"` already recurses: push the image itself,
   then walk its children at `inner`.

`crates/ui/src/screen/tests.rs` pins both
(`a_text_that_authors_its_own_offset_with_no_wrapping_item_positions_itself_by_it`,
`an_image_used_as_a_positioned_container_collects_its_own_children`).

### Which archive copy of a shared HD grid file is read: kept, and a real disagreement found

**Kept: this project's own `oag_assets::Archives::read_name` precedence**,
unchanged - `DATA02.PSARC`'s flat copy of `grid_00.xml`..`grid_07.xml`, the
same reading `crates/hd/src/campaign.rs`'s own module doc already
documents. The driving brief asked this be settled by measurement where
possible, RPCS3 otherwise; this pass took the offline half of that (diffing
the archive copies directly) and found something worth recording before
deciding whether to spend an RPCS3 boot on it:

**`DATA02`'s flat `Gold`/`Silver`/`Bronze` values equal `DATA04`/`DATA06`'s
per-difficulty copies' `hard` rung, not the `medium` one.** Four
non-dummy-valued cells checked in `grid_00.xml` (`grid0_1_2`, `grid0_2_2`,
`grid0_3_2`, `grid0_4_2`) all agree: e.g. `grid0_2_2`'s flat targets are
`11100`/`11400`/`12000`, matching `DATA04`/`DATA06`'s own `hard` rung
(`11100`/`11400`/`12000`) exactly, **not** `medium`
(`11400`/`11700`/`12300`). This contradicts
`oag_tables::race_campaign::Cell::gold`'s own doc comment, which reads
"on a cell with `difficulty_targets`, this is that rung's own `medium`
value" - true for a cell *authored* with the per-difficulty shape, but
`DATA02`'s flat copy of the same grid is a **separate file**, and its own
numbers are the hard rung's, not medium's. Not itself a bug to fix (both
readings are correct for the file each one parses); a genuine, measured
disagreement between the disc's own three copies of "the same" grid, left
for whoever picks up the RPCS3 half of this question. **Not RPCS3-verified
this pass** - which rung the real screen shows by default (if the flat and
per-difficulty copies really do disagree this way generally, "default" may
not even be `medium`) needs a boot this pass did not spend on it, per its
own budget; see [Open](#open) below.

### The stray hex outline was `Selector`, not a seventh cell - fixed 2026-09-21

**Not the sixth cell's own hex, the hypothesis this thread opened with -
`Selector` centred on the wrong rect.** `grid0`'s six cells
(`grid0_3_1`/`grid0_5_1`/`grid0_2_2`/`grid0_4_2`/`grid0_1_2`/`grid0_3_2`,
read directly off the real disc's `grid_00.xml` through
`Cell::grid_coords`) all resolve to one cohesive staggered cluster -
`grid0_5_1` sits one column right of the selected `grid0_3_1`, exactly
where `GridController`'s own per-column `<Item OffsetX>` places it, not
isolated. The stray outline sat well past that cluster, over the detail
column's own dead space, and moved with `Selector`'s own semi-transparent
`Hexagon_HD_THICK_OUT.mip` colour (`0x3fffffff`) - confirmed by
instrumenting the draw call directly rather than by reading the XML cold.

**Root cause: `hex_rect` (`crates/ui-screens/src/campaign.rs`) tried `Medal_{x}_{y}`
before `Outline_{x}_{y}`, and HD's `Medal_` widget is not hex-sized.** Both
prefixes are interchangeable on Pulse - `hex_filled.mip`/`hex_outline.mip`
are both a plain 32x32 hex, so whichever the function found first gave the
same rect. HD's own `Medal_{x}_{y}` sources `Hexmedal_HD.mip`, a shared
1024x256 multi-colour atlas, not a single hex, and authors no
`width`/`height` of its own to say otherwise - so `hex_rect` returned the
whole atlas's size, `[470, 332, 1024, 256]` for `grid0_5_1`'s own slot, as
"the hex's rect". `centred_selector_draw` then centred a 128x64 sprite
inside that box, landing it near `(805, 430)` - visually detached from
every real hex, which all sit inside `x∈[230,540], y∈[330,400]` on a
1920x1080 capture. **HD authors a `Medal_{x}_{y}` widget for every grid
slot in the 7x5 template, occupied or not** (`Bg_0_0`..`Bg_6_4` and
siblings, all declared unconditionally in `CellMode_Definition.xml`), so
this fired for every selected HD cell, not just this one - `grid0_2_2` and
every other cell tried during the RPCS3 pass below would have shown the
same detached cursor.

Fixed by swapping `hex_rect`'s own prefix order to `["Outline_",
"Medal_"]` - `Outline_` is always present and always single-hex-sized on
both titles, so it is the reliable source of a hex's own rect; `Medal_`
stays as a fallback for the same reason it was tried at all. Confirmed by
re-instrumenting the same draw call after the fix: `Selector` now resolves
to `hex=[350, 332, 128, 64]`, drawn at the identical rect - exactly
`Outline_3_1`'s own position and size, since `Selector`'s widget authors no
width/height of its own either and so takes the hex's exact size, making
the centring term zero. Confidence 95: reproduced directly (before/after
capture, `before-cell-select.png` vs
`after-cell-select.png`, this session's own files, not committed - game
content) and pinned by `hex_rect_prefers_outline_over_an_oversized_medal_atlas`
(`crates/ui-screens/src/campaign/tests.rs`), a synthetic fixture asserting
`hex_rect` resolves to `Outline_0_0`'s 32x32 rect rather than a
neighbouring `Medal_0_0`'s 1024x256 one at the same slot. Not full
confidence only because the real disc's `Selector` alpha blend was not
independently re-verified against RPCS3 in this pass - the position fix is
geometric and does not depend on that.

**Also affects HD's own hit-testing, not just the draw**: `hex_rect` is the
same rect `crate::campaign::pointer::hit` tests a click against
(`pointer::grid_targets`/`cell_targets`), shared with Pulse. The fix
shrinks every HD cell's own clickable box from the atlas's 1024x256 down to
the real 128x64 hex - a correctness fix there too, not just cosmetic;
before this, adjacent HD cells' giant hitboxes would have overlapped each
other's whole detail column. Pulse's own pointer tests are unaffected: 
their fixture returns the same 32x32 `Placed` for every `src`, so the
prefix swap is a no-op for them (`crates/ui-screens/src/campaign/tests.rs`'s own
353-test run stayed green). Nobody has clicked an HD cell in this build
before this pass - step 3 below is the first live exercise of this path.

**A related, not-yet-visible latent bug the same investigation found and
left open**: `tinted_medal_draw`/`sprite_draw` feed the same unauthored
`Medal_{x}_{y}` widgets through `image.width.unwrap_or(placed.width)` when
an actual medal *is* drawn (`model.medal_at(x, y).is_some()`), which on HD
means the same 1024x256 atlas rather than a cropped single-colour hex -
untested this pass because a fresh profile earns no medals, so
`tinted_medal_draw` was never reached for any HD cell captured. Whoever
next drives a podium finish on an HD cell (this thread's own step 3, or a
future pass) should check the medal glyph's own size once one exists to
earn - if it renders oversized the same way `Selector` did, `Hexmedal_HD.mip`
likely packs each colour as a horizontal frame `sprite_draw`'s `u`/`v`/
`texture_width`/`texture_height` fields would need to select, not something
`hex_rect`'s own fix touches.

### That latent bug was real and is fixed - 2026-09-27

**Confirmed by seeding a `records.toml` with earned medals rather than
waiting for a live podium finish** - `--menu-page cell-select` reads that
file the same "read, never write" way a live session does
(`crate::capture::campaign_page::campaign_page`'s own `records` parameter),
so three synthetic `[[campaign]]` rows (`grid8_2_1` gold, `grid8_4_1`
silver, `grid8_3_1` bronze - Fury's own first tier, the campaign this build
defaults to) put a real medal glyph on screen with no race actually run.
Before this fix, the whole 1024x256 `Hexmedal_HD` atlas - every tier, every
frame of what turned out to be a many-frame rotation strip - drew stretched
across each occupied hex and multiplied by a flat swatch on top,
`before-cell-select.png`'s own smear of overlapping medal renders spilling
past the hex grid into the detail column's own text. Not committed (game
content); reproducible with the same `--menu-page cell-select` capture.

**Root cause, precisely**: `hd_cell_draw_list`'s own `Medal_{x}_{y}` arm
called `tinted_medal_draw(image, placed, medal_argb(medal))`, and neither
half of that was right for HD. `tinted_medal_draw` (still correct for
Pulse's own plain-white `hex_filled.mip`) draws at `image.width.unwrap_or(placed.width)`
- the unauthored widget's own XML gives no size, so this fell back to the
*placed* size, which for `Hexmedal_HD.mip` is the whole atlas, not a hex.
And `medal_argb` multiplies a flat tier swatch over whatever draws - correct
for a plain white hex, actively wrong for an atlas frame that already
carries the tier's own baked-in colour.

**The fix, and the evidence pinning its numbers**: `oag_ui_screens::campaign::hd::hd_medal_frame`
crops one 60x60 frame of the correct tier and `hd_tinted_medal_draw` draws it
at the widget's own authored `image.x`/`image.y` (no tint) - unchanged from
the pre-fix code's own position, which was always right; only the size and
crop were wrong. **An earlier draft of this fix centred the crop on
`Outline_{x}_{y}`'s own hex instead**, the same `hex_rect` idiom `Selector`
already uses - plausible, but wrong: `CellMode_Definition.xml`'s own `<Item>`
grouping shows every `Medal_{x}_{y}` sits in its own item, offset a constant
`(+7, +2)` from `Bg_{x}_{y}`/`Outline_{x}_{y}`'s own item at the same slot,
checked across all seven columns. That is the disc's own registration
between the medal layer and the hex layer, authored once, not a per-column
tune a runtime centring formula could reproduce - the centred draft's own
`(+34, +2)` overshot the real `(+7, +2)` by 27px in `x` on every column
(`y` only agreed by coincidence: both `+2`, for unrelated reasons - the
disc's own constant on one side, half a 4px size delta on the other).
Reverted in favour of the authored position; see `hd_tinted_medal_draw`'s
own doc for the seven offset pairs and the visible before/after. The crop
rect is not a guess - `DATA06.PSARC`'s own
`Cell Selection` variant authors the identical crop on its own `Target0/1/2
Medal` widgets, the only place either archive authors a `u`/`v`/`TxtrWidth`/
`TxtrHeight` sub-rect of this texture at all: `width="60" height="60" u="0"`
on all three, `v="0"`/`"61"`/`"122"` for `Target0`/`1`/`2`, which this file's
own `hd_cell_draw_list` already reads as gold/silver/bronze respectively.
Confidence 90 on the crop rect (a real widget's own authored attributes for
the identical texture, on the same title's own screen family); confidence
95 that this was the actual bug (before/after capture, see below).
Cross-checked independently by decoding `Hexmedal_HD.gtf` directly
(`oag_texture::gtf::Gtf::parse`) and reading the raster back: the two
readings only agree once a Y-flip between this project's own raster order
and the GPU's `V` convention is accounted for (unmeasured which side is
"backwards" - not worth a second GTF reader to settle when the disc's own
widget already gives the numbers a caller needs). See
`crates/ui-screens/src/campaign/hd.rs`'s own `hd_medal_frame` doc for the full
reconciliation, and `crates/hd/tests/campaign_selection_ground_truth.rs`'s
`target_medal_widgets_author_the_hexmedal_atlas_crop_hd_medal_frame_reads`
for the disc-backed pin.

**Which rotation frame is "the" icon**: `u=0` matches `Target0 Medal`'s own
choice, and two independent RPCS3 captures agree it does not visibly
animate over the timescale a capture script's own button presses span -
`02-square.png` and `01-down.png`
(a different moment in the same drive script, `grid8_3_2`'s own `TARGET
200 (NOVICE)` row in both) show pixel-indistinguishable gold/silver/bronze
icons once cropped to the same window. Most of that directory's other
frames (`00-default.png`, `10-default.png`, `11-down.png`) are still too
interlace-corrupted mid-transition captures to use. **Not full
confidence**: those two comparable frames are themselves low-resolution
and compression-softened, so a flat, simple hexagon is all either shows -
neither clearly resolves the swirl/ribbon detail this section's own decoded
atlas frame carries, so this is consistent with a static `u=0` read but
does not independently confirm it is *this* atlas rather than some other
plain medal glyph. Left as "chosen, with two frames' worth of static
corroboration" rather than fully measured - still the same "one endpoint"
idiom `SELECTOR_TINT` uses, just less uncertain than before.

**Position correction, same day**: a first draft of this fix centred the
crop on `Outline_{x}_{y}`'s own hex rect (`hex_rect`, the same idiom
`Selector` already uses) rather than the widget's own authored position.
Wrong: `CellMode_Definition.xml`'s own `<Item>` grouping shows every
`Medal_{x}_{y}` sits in its own item, offset a **constant** `(+7, +2)` from
`Bg_{x}_{y}`/`Outline_{x}_{y}`'s own item at the same slot, checked across
all seven columns - the disc's own registration between the medal layer and
the hex layer, authored once, not a per-column tune. The centred draft's own
`(+34, +2)` (half the 60x60 crop's own delta from the 128x64 hex) overshot
the real `(+7, +2)` by 27px in `x` - `y` only agreed by coincidence (both
`+2`, for unrelated reasons: the disc's constant on one side, half a 4px
size delta on the other). `hd_tinted_medal_draw` now draws at the widget's
own `image.x`/`image.y` instead, matching the pre-fix code's own position
(which was always right - only the crop and tint were wrong).

**A second, real bug found while re-verifying against that same RPCS3
frame - fixed the same pass**: `EPoints Title` (`hd_cell_draw_list`) read
`format!("{:02}/{:02} POINTS", grid_summary.gold_medals, grid_summary.cell_count)`,
confused with `Grid Selection`'s own, different `Points`/`Medals Title`
field (which genuinely is `gold_medals`/`cell_count`). The disc's own
`<Values string="00/16 POINTS">` is a dummy placeholder, not the runtime
format; `02-square.png` (`grid8_3_2` selected, fresh zero-medal profile)
reads `"0/21 POINTS"` - not zero-padded, and `21` is `grid_summary.max_points`
(`3 * cell_count`), not `cell_count` itself. Fixed to
`format!("{}/{} POINTS", grid_summary.points_earned, grid_summary.max_points)`.
Confidence 90 on the **denominator and the padding** - one live capture on
the exact grid this thread already had a decoded `grid_08.xml` for
(`NitroElimElite/Skilled/Novice Target="200"` on `grid8_3_2` matches
`02-square.png`'s own `"TARGET 200 (NOVICE)"` exactly), giving `21` as
`max_points` unambiguously and confirming no zero-pad. **Lower on the
numerator's own field**: the capture is a fresh, zero-medal profile, so
`points_earned` and `gold_medals` both read `0` there and the frame alone
cannot tell the two apart - the choice of `points_earned` over `gold_medals`
rests on the `"POINTS"` label itself (`gold_medals` is a medal *count*, not
a point total) and on `Grid Selection`'s own sibling field `TotPoints`
already reading `points_earned`/`max_points` the same way, not on a second
capture with an earned medal. Not yet cross-checked against a second grid's
own numbers either way.

**A third finding, real but left open rather than fixed this pass**: that
same RPCS3 frame's `TARGET 200 (NOVICE)` row shows three lit, shaded medal
icons beside `1ST`/`2ND`/`3RD` - not the plain grey `Subtitle_Arrow_HD.gtf`
bullet `hd_cell_draw_list` draws today for `Target0/1/2 Image` (gated on
`targets_visible`, drawn unmodified via `image_draw`). An earlier read of
this pass's own attributed those icons to `MedalModelGold`/`Silver`/`Bronze`
(the 3-D trophy `<ImageModel>` `docs/formats/hd-endrace-screens.md`
documents for `Results`, already known **not collected** by this build's
screen parser at all) - wrong, caught by checking directly:
`CellMode_Definition.xml` (either archive's copy) authors no `ImageModel`/
`Trophies`/`MedalModel` anywhere on `Cell Selection` at all
(`grep -n 'ImageModel\|Trophies\|MedalModel'` over both, no match) - so
these are not 3-D trophies. **What they are instead is inferred, not
independently confirmed by the pixels themselves**: every `.xml` this
project holds an extracted copy of was greped for `Hexmedal`
(`*.xml` and `*.xml` -
not a full disc-wide sweep, only the front-end screens this project has
already pulled a copy of), and the *only* widgets that source it anywhere
on either archive's `Cell Selection` are `Medal_{x}_{y}` (both archives, no
crop authored) and `DATA06`'s own `Target0/1/2 Medal` (`width="60"
height="60" u="0"`, `v="0"/"61"/"122"` - the exact numbers `hd_medal_frame`
already reads as evidence, see above); nothing else on either screen names
a medal-shaped 2-D asset at all. The captured icon itself, zoomed, is too
compression-softened to independently confirm it carries the same
swirl/ribbon detail this section's own decoded atlas frame does - a plain,
flat hexagon is all either resolves - so the identification rests on
process of elimination (not a trophy, nothing else on the disc is a
plausible source) rather than a pixel match. Taken together with `DATA02`'s
own `Target0/1/2 Image` (`Subtitle_Arrow_HD.gtf`, no `Hexmedal_HD` reference
at all), this is first-party evidence the real PS3 renders `Cell Selection`
off `DATA06`, not `DATA02` - the same open question

**A second screen checked and ruled clean - `EndRace Results`,
2026-09-27**: `Target0/1/2 Image` on `EndRace Results`
(`endrace-0{2..6}.xml`, every archive copy this
project has extracted) **does** author a real crop of `Hexmedal_HD.mip` -
`width="60" height="60" U="0"`, `V="0"/"61"/"122"` for `Target0`/`1`/`2`,
matching `hd_medal_frame`'s own numbers exactly (a second independent
confirmation, on a second screen - `DATA06`'s `Cell Selection` `Target0/1/2
Medal` was the first). A fourth widget on the same screen, `Single Target
Image` (for a mode with one target rather than three), authors the
identical `60x60`/`u=0`/`v=0` crop too - a third confirming instance of the
gold row specifically.

But none of it ever draws: **this is not a runtime skip, it is a
compile-time-fixed list**. `oag_hd::endrace::EXTRA_TEXTURES`
(`crates/hd/src/endrace.rs`) is the complete set of textures
`oag_game::endrace::load_hd` extends the front-end's base sheet with for
this screen, and it names exactly one file - `Title_Arrow_HD.gtf` -
`Hexmedal_HD` is not in it, on any code path: the same constant builds the
sheet whether the caller is a live session (`crate::app::session::endrace`,
which passes `shell.sprites` - the plain front-end sheet, not the
campaign-extended one `renderer_set_sprites` only ever uploads to the GPU
transiently while campaign screens are up) or `--menu-page endrace-results`.
So `hd_results_draw_list`'s own image loop (`crates/ui-screens/src/endrace/hd.rs`)
finds no sprite for any of these four widgets and skips them (`sprites(&image.src)`
answers `None`), the same absence the sibling `Target0`/`1`/`2` *text*
widgets are already explicitly given. Net effect: the whole target row
draws nothing on `Results`, in any session, not a wrong render - an honest
absence (`--menu-page endrace-results`, checked directly,
`endrace-results.png`), not a
second instance of this bug. `EndRace Rewards`'s own XML has no `Hexmedal`
reference at all, on any copy - nothing to check there.
`docs/ui/campaign-screens.md`'s "Wipeout HD/Fury: `Campaign Selection`"
section below already measured for that screen alone, now with a second,
independent data point pointing the same way for `Cell Selection` too.
**Adopted, 2026-09-27**: `oag_game::campaign::load_hd` now reads `DATA06`'s
copy of `CellMode_Definition.xml` for `Grid Selection`/`Cell Selection` too,
not only `Campaign Selection`/`Grid Selection Fury` - see "Wipeout HD/Fury:
the TARGET block reads `DATA06` too" below for the full argument (a general
last-wins archive-overlay rule plus this section's own per-widget RPCS3
confirmation) and what changed once the switch landed (`bBg_x_y`, the
repositioned `GridController`, the `Target0/1/2 Medal` icon row, the
reflowed detail column, and the mode-dependent `TARGET` header text a fresh
capture round found once the medals were finally visible to check against).

**Reproducing any of this without a real podium finish**: `--menu-page
cell-select` reads `<config dir>/oag/records.toml` the same "read, never
write" way a live session does. Point `XDG_CONFIG_HOME` at a scratch
directory with its own `oag/records.toml` (`dirs::config_dir()` honours it)
rather than editing the real, shared `~/.config/oag/records.toml` - e.g.:

```sh
mkdir -p <scratch>/hd-medals/scratch-cfg/oag
cat > <scratch>/hd-medals/scratch-cfg/oag/records.toml <<'EOF'
[[campaign]]
title = "wipeout hd"
cell = "grid8_2_1"
best_medal = "gold"
best_difficulty = "hard"
EOF
XDG_CONFIG_HOME=<scratch>/hd-medals/scratch-cfg cargo run -q -p oag-game -- \
  data/images/hdfury-ps3-eu-dec.iso --menu-page cell-select --no-audio \
  --screenshot <scratch>/hd-medals/cell-select.png
```

## One shape per difficulty, not just one colour per tier - confirmed 2026-09-28

**The observation from play - HD medals reflect three
difficulties, and each difficulty's own medal has a different icon shape -
is confirmed, measured directly off the disc's own texture data, not
inferred from play alone.**

### The atlas itself: two archives, two different heights

`Data\FE\Images\Hexmedal_HD.gtf` (and its `.mip`-spelled sibling
`Medal_{x}_{y}` sources - see [`hd_medal_frame`](../../crates/ui-screens/src/campaign/hd.rs)'s
own doc) exists on two archives that disagree, the same shape
`CellMode_Definition.xml`'s own `DATA02`/`DATA06` split already established
for the screen XML:

| Archive | Size | Decodes to | Content |
| --- | --- | --- | --- |
| `DATA02.PSARC` | 262,272 bytes | `1024x256` | One icon shape (a swirl/spiral emblem), three tier rows (gold/silver/bronze, `v=0/61/122`, `TxtrHeight=60`) - the flat-schema archive's own copy. |
| `DATA04.PSARC` | 786,560 bytes | `1024x768` - **exactly 3x** | Three `1024x256`-shaped blocks stacked, each with its own three tier rows at the same `v=0/61/122` spacing *within its own block* - the per-difficulty archive's own copy, carried alongside its `grid_00.xml`..`grid_07.xml` (`docs/formats/race-campaign.md`'s HD archive table). |

Measured directly: `oag-unpack extract` off `hdfury-ps3-eu-dec.iso`, then
`oag-assets`' own `psarc_cat` example against each archive's
`/data/fe/images/hexmedal_hd.gtf`, then `oag-texture`'s own `gtf_to_png`
example to decode and view both. `DATA00`/`DATA06` carry **no** copy of
this file at all - only `DATA02` and `DATA04` do, which is what makes
`oag_assets::Archives::read_name`'s ordinary precedence (searches the bulk
archive first) matter: it lands on `DATA02`'s shorter copy, not `DATA04`'s.

The three blocks hold visibly different icon **shapes**, not only colour -
read off `DATA04`'s own decoded atlas, row-content bands measured
programmatically (alpha-per-row) rather than eyeballed:

- A **plain, unadorned hex** - the block nearest the raster's own bottom
  edge, `v=0..182` after the Y-flip `hd_medal_frame`'s own doc already
  reconciles for the shorter atlas.
- A **hook/"cane"-shaped emblem** - the middle block, `v=183..365`.
- A **swirl/spiral emblem** - the block farthest from the raster's bottom
  edge, `v=366..548`. This is the *only* shape `DATA02`'s shorter, flat
  atlas carries.

Block pitch (`183` - three `60`px tier rows at `61`-pitch each, `3*61 =
183`) is measured off the decoded atlas's own content bands, not an
authored crop: no widget on either archive's `CellMode_Definition.xml`
sources a `v` past `122`, so there is nothing to cross-check this specific
number against the way the `61` tier spacing is already cross-checked
(`Target0/1/2 Medal`'s own authored `width="60" height="60" u="0"
v="0"/"61"/"122"`). Confidence 60 on the `183` pitch itself.

### Which block is which difficulty: measured on RPCS3, 2026-09-28

**Falsifier check, explicit**: the observation would be falsified if the
atlas held only three frames (it holds many more - see the existing
"many-frame rotation strip" finding below) or if a live screen showed the
same icon at every difficulty. Neither happened - the atlas genuinely
carries three shapes, and this project's own render (below) shows three
different shapes drawn for three different stored difficulties.

**Confirmed on a live RPCS3 frame.** `easy/novice = plain hex (v-block 0)`,
`medium/skilled = cane (v-block 1)`, `hard/elite = swirl (v-block 2)` - the
mapping this section previously reasoned to from convergent evidence alone -
is now a direct capture read: `browse --screen "Cell Selection" --button
triangle --steps 6` (recipe and full navigation notes in
`docs/reverse-engineering/rpcs3-capture.md`'s "Cell Selection:
`DifficultyButton` toggle, per-rung icon shape" section) landed on `grid8_3_1`
(`Fury`, `Race`, Talon's Junction, Venom, weapons on, 3 laps - the
first-reached cell on a default `Main Menu` -> `Cell Selection` walk with no
d-pad input) and cycled its `Target0/1/2 Medal` row through two full
`NOVICE -> SKILLED -> ELITE` cycles. Reading is by the frame's own `AI
DIFFICULTY (<rung>)` footer text, not press count (face-button presses drop
at ~9 fps and leave no `TTY.log` line):

| Rung (footer text) | Icon shape | Frames |
| --- | --- | --- |
| `NOVICE` | plain hex | `03.png`, `06.png` |
| `SKILLED` | cane/hook | `01.png`, `04.png` |
| `ELITE` | swirl | `02.png`, `05.png` |

Two independent frames per rung, one boot, one cell, one mode (`Race`) -
confidence 90, not higher, per `hd_medal_frame`'s own doc comment. This
project's own render of the identical cell at its fixed default browsed rung
(`--menu-page cell-select`, `CellSelection::new`'s `Difficulty::Medium`
default) draws the same cane shape at `TARGET (SKILLED)` - an internal
consistency check, not a second independent capture. **`00.png` (the
unpressed frame) is not usable evidence of anything**: it is a comb-artifact
mid-transition capture (`browse` screenshots it with no settle at all - see
`rpcs3-capture.md`'s own account), and inferring its rung from the three-rung
cycle's own periodicity against `01.png` would assume the first
`DifficultyButton` press did not drop, which is exactly the kind of
press-count reasoning this same page's own "pair by footer text, not press
count" rule exists to rule out. The pre-press rung on this boot is simply
unknown. **Not reproduced this pass**: a second boot, or an
`Elimination`/`NitroBattle` cell (whose own target triple is separately
named `Novice`/`Skilled`/`Elite` rather than `1st`/`2nd`/`3rd` - see
"measured on RPCS3" above); `browse`'s own `--nav` plan is dead once
`--screen` is reached (breaks the walk loop before `navigate()` fires), so
reaching a *different* cell than the default needs a different driver than
the one used here.

**A second, unplanned finding: the footer's `DIFFICULTY` prompt is
mode-dependent text, not the fixed string the 2026-09-25 section below
assumed.** Every frame from this pass's own `grid8_3_1` boot (`Race`,
`TARGET (<rung>)`, `1st`/`2nd`/`3rd`) reads **`AI DIFFICULTY (<rung>)`**, not
the bare `DIFFICULTY (<rung>)` the 2026-09-25 section records - and that is
not a crop that clipped an `AI` off: re-checking that section's own source
frames (`02-triangle.png`,
`difficulty-icon-zoom.png`)
directly, both are `grid8_3_2` (`Eliminator`, The Amphiseum, `TARGET 200
(<rung>)`), and both genuinely read the bare `DIFFICULTY (<rung>)` with no
`AI` - a wider crop of the same frame confirms nothing is cut off to its
left. A third, independent, pre-existing capture of `grid8_3_1` itself -
`data/reference/hd-capture/talons-matched/screen-Cell-Selection.png`
(2026-09-13, a different boot entirely) - also reads `AI DIFFICULTY
(NOVICE)`, agreeing with this pass's own `grid8_3_1` reading rather than the
2026-09-25 `grid8_3_2` one. So the pattern across three boots is consistent
with the prompt depending on the cell's own mode (`AI DIFFICULTY` for
`Race`, bare `DIFFICULTY` for `Eliminator`) rather than being one fixed
string - not itself confirmed against a third mode family, and not chased
further this pass, but recorded here rather than silently generalised from
either single-mode reading. **Left for the lead to route**: this bears
directly on `pulse-cellsel`'s own `DIFFICULTY (<rung>)` runtime-prompt work,
which this section's own 2026-09-25 write-up (below) is the source this
pass found the mismatch against.

The convergent-evidence reasoning that predicted this mapping before any
capture existed: `DATA02`'s shorter, flat-schema copy - the one every
pre-Fury cell effectively used before per-difficulty targets existed -
carries *only* the swirl shape, and
`docs/ghidra/functions/ps3-hdfury-eu/race-campaign.md`'s
`SaveData_MigrateCellMedalsToHardElite` credits exactly that pre-existing,
difficulty-less medal at `HARD`/`ELITE` when migrating an old save. The
swirl icon and the hardest rung were the two things that pre-existed the
difficulty split, and the migration equates them - a reading two independent
facts agreed on, now corroborated rather than merely argued for.

**This pass's own boot did not run on a fresh profile and says nothing about
the default rung.** An existing (non-fresh) save was on disk - moving it
aside was refused by this session's own permission classifier as an edit to
the user's real `~/.config/rpcs3` outside the repo - and `00.png` (before
any `DifficultyButton` press) is a comb-artifact frame per the note above,
unreadable regardless of the profile. A separate, pre-existing capture does
carry a clean arrival reading of this same cell: `data/reference/hd-capture/talons-matched/screen-Cell-Selection.png`
(2026-09-13, a settled `--nav-shots` frame taken before any
`DifficultyButton` press) reads `AI DIFFICULTY (NOVICE)` on `grid8_3_1` -
see `docs/reverse-engineering/rpcs3-capture.md`'s own account for why that
frame is trustworthy where this pass's `00.png` is not. Whether *that*
profile was itself fresh is unverified, so this corroborates rather than
settles the earlier "fresh-profile default reads `NOVICE`" finding.
`CellSelection::difficulty`'s own `Difficulty::Medium` (`SKILLED`) default
versus RPCS3's `NOVICE` stays open, per the 2026-09-25 section below - not
this pass's to fix.

### The fix, and this project's own render as an internal consistency check

Two bugs, both in `oag_game::campaign::load_hd` (`crates/game/src/campaign.rs`),
kept this build drawing `DATA02`'s shorter atlas everywhere despite the
taller one being on disc:

1. **`Target0/1/2 Medal`** (spelled `.gtf`, read through `OTHER_TEXTURES`)
   and **`Medal_{x}_{y}`** (spelled `.mip`, read through `HEX_TEXTURES`) are
   two different shelvings of the *same* archive file, in two different
   loops - fixing the archive precedence in one and not the other still
   left one of the two widgets drawing off the wrong copy. Both loops now
   share one `read_hd_texture` helper that asks `DATA04` for this one path
   by name (`Archives::read_every_name`, filtered by archive label) rather
   than taking whichever archive `read_name`'s ordinary "bulk archive
   first" precedence happens to try first.
2. `oag_ui_screens::campaign::hd::hd_medal_frame` took only a medal tier, always
   cropping `v-block 0` - the atlas's *height* changed but nothing selected
   a different block. It now takes a [`Difficulty`](../../crates/tables/src/race_campaign.rs)
   too: the currently-browsed one for `Target0/1/2 Medal`'s own crop (that
   row is a live target-threshold indicator, not a saved result), and the
   cell's own earned difficulty for `Medal_{x}_{y}`'s (the grid overview
   badge, keyed on `oag_records::CampaignRecord::best_difficulty` -
   see that field's own doc for the storage model this project chose, and
   why it is chosen rather than measured).

**Not independent confirmation of the mapping** - this project's own crop
math matching the atlas's own content bands proves the *code* is internally
consistent, not that the original draws Easy as the plain hex - but it is a
useful end-to-end check that the archive fix, the block arithmetic and the
difficulty plumbing agree with each other. Seeding
`records.toml` with
`best_difficulty = "easy"`/`"medium"`/`"hard"` on `grid8_2_1` and rendering
`--menu-page cell-select` (recipe above) drew the plain hex, the cane and
the swirl respectively on the `Medal_{x}_{y}` grid badge (keyed on the
seeded `best_difficulty`) - not committed (game content, a scratch directory, not kept is
gitignored), reproducible with the recipe above.
**Correction, 2026-09-28**: the `Target0/1/2 Medal` row does **not** vary
with the seeded record the way the paragraph here previously claimed.
`model.difficulty()` is `CellSelection`'s own single browsed-rung field, and
`--menu-page cell-select` has no session to cycle `DifficultyButton` through
at all - `CellSelection::new` hardwires it to `Difficulty::Medium`
(`crates/ui-screens/src/campaign.rs`), so every `--menu-page cell-select` render
draws `Target0/1/2 Medal` at the cane shape regardless of what
`best_difficulty` a scratch `records.toml` seeds. Only `Medal_{x}_{y}` reads
the seeded value. This pass's own render
 is the
`Target0/1/2 Medal` row's actual internal-consistency check - one rung
(`Medium`/`SKILLED`), matching the live RPCS3 read above at that same rung.

## Wipeout HD/Fury: the TARGET block reads `DATA06` too, 2026-09-27

The report that medals render wrong had a second cause
flagged but not chased by the pass above: `Cell Selection`'s `Target0/1/2
Image` drew a plain grey `Subtitle_Arrow_HD.gtf` bullet on every
`TimeTrial`/`Zone`/`Elimination`/`SpeedLap` cell, needing no earned medal to
see - unlike the hex-badge bug, visible on every fresh profile. This pass
closes it by switching `Cell Selection`'s own screen source, not by grafting
one widget onto the old screen.

### Archive precedence, settled on paper before RPCS3 booted

`CellMode_Definition.xml` is one path on two archives (`DATA02`, `DATA06`).
`oag_hd::campaign::SCREEN_ENTRY`'s own doc already had `DATA06` as a later,
Fury-era build (measured: it alone carries `Campaign Selection`/`Grid
Selection Fury`), but stopped short of the general rule that would extend
that to `Cell Selection` too. This section's own "`DATA00`'s copy is the
live one" measurement gives it: `TTY.log`'s own archive load order is
`data01, data02, data03, data04, data05, data06, data00` - `DATA06` loads
after `DATA02`, and `DATA00`'s own load-last, its-own-copy-wins behaviour
(confirmed by a `sys_fs_stat` probe naming a file only `DATA00`'s `skin.xml`
has) is evidence of a **last-wins overlay**, not just a discovery order.
`CellMode_Definition.xml` has no `DATA00` copy at all, so among the two
archives that do carry it, `DATA06` - loading after `DATA02` - wins the
same way. Confidence 85, from two converging lines: this general rule, and
a direct per-screen confirmation - the medal icons below only exist on
`DATA06`'s own `Target0/1/2 Medal` widget, and a live RPCS3 frame shows
them.

`oag_game::campaign::load_hd` (`crates/game/src/campaign.rs`) now reads
`DATA06`'s copy for `Grid Selection`/`Cell Selection` directly (by archive
label, the same way it already did for `Campaign Selection`/`Grid Selection
Fury`), one parse serving all four screens. Not a merge: `DATA06`'s `Cell
Selection` draws *whole* - its own `bBg_x_y` layer, its own repositioned
`GridController` (`OffsetX="240" OffsetY="370"`, was `"170"`/`"230"`), its
own `Event`/`Track`/`Speed Class`/`Weapons` emblem layout and
`RightColumnText` panel - not a graft of `DATA06`'s medal icons onto
`DATA02`'s otherwise-unchanged screen (`oag_ui_screens::campaign::hd`'s own module
doc, "The winning archive", has the complete widget diff). Every
`OffsetX`/`OffsetY` difference draws correctly with no code change at all:
`oag_ui::screen`'s widget collector already folds offsets generically, and
the new `<Bracket>` borders around the emblems and the target row have no
parser arm (the same "silently dropped, not drawn wrong" rule
`oag_ui_screens::campaign::selection` already established for `Campaign
Selection`'s own `Bracket`).

**Left unswitched, deliberately**: the sixteen `grid_00.xml`..`grid_15.xml`
grid files still read through the unchanged archive precedence (`DATA02`'s
flat-schema copy for `grid_00`..`07`), even though the same rule argues
`DATA06`'s per-difficulty copy is equally live - see "A base-HD grid's own
precedence, not settled this pass" below. Switching a screen's widgets and
switching the campaign's own medal-law numbers are different-sized changes;
only the first was in this lane's scope.

### What actually needed fixing beyond the archive switch

Three real bugs surfaced once the medal icons were finally visible to check
against a live frame, all in `oag_ui_screens::campaign::hd::hd_cell_draw_list`
(`crates/ui-screens/src/campaign/hd.rs`) - see that file's own doc comments on
`hd_target_title`/`hd_target_value`/`hd_format_centiseconds` for the full
capture-by-capture evidence:

1. **`Target0/1/2 Medal` looked up its own texture and found nothing.** The
   widget spells its `src` as `Data\FE\Images\Hexmedal_HD.gtf`, but this
   build's sprite sheet only shelved that file under the `.mip` spelling
   `Medal_{x}_{y}` uses (`oag_hd::campaign::HEX_TEXTURES`'s own rewrite).
   Fixed by adding the `.gtf` spelling to `oag_hd::campaign::OTHER_TEXTURES`
   too - a second, deliberate shelving of the same decoded texture under
   the second spelling a widget actually asks for.
2. **`weapons_visible`/`targets_visible` excluded modes the real screen
   shows them on.** `grid8_3_1` (`Race`) shows a `TARGET (NOVICE)` row the
   pre-switch code's own mode list excluded; `grid8_3_2` (`Elimination`)
   shows a `WEAPONS ON` row a different mode list excluded. Three of three
   sampled cells across three different modes (`Race`, `Speed Lap`,
   `Elimination`) show both rows, and every cell on the disc authors both
   fields regardless of mode - both gates are unconditional now.
3. **The TARGET header and its three values are mode-dependent text, not
   one idstring plus a bare number.** `grid8_3_1`/`grid8_4_2`/`grid8_3_2`
   read `"TARGET (NOVICE)"`/`"TARGET LAP TIME (NOVICE)"`/`"TARGET 200
   (NOVICE)"` and `"1ST"/"2ND"/"3RD"` beside gold/silver/bronze icons - none
   of which the pre-switch `target_value`/a bare `IG_HUD_TARGET` read could
   produce. `hd_target_title`/`hd_target_value` compose it from the mode,
   the difficulty rung and (for `Elimination`/`NitroBattle` -
   `campaign_grids_ground_truth.rs`'s own
   `eliminationfamily_cells_carry_a_real_nitro_triple_and_a_dummy_flat_one`
   ground-truths that pairing against the real disc) the cell's own nitro
   target.

### Captures

a scratch directory, not kept: `fury-race-3-1.png` (`grid8_3_1`,
`Race`), `fury-speedlap-4-2.png` (`grid8_4_2`, `Speed Lap`) - both fresh RPCS3
captures this pass took (own config, Xvfb `:92`, audio off); `grid8_3_2`
(`Elimination`) reuses the earlier pass's own
`02-square.png`, not recaptured. This
build's own before/after: `after-cell-select.png` (medal icon missing, the
`.gtf`/`.mip` bug above, on `grid8_2_1`/`NitroBattle`) through
`after-cell-select-4.png` (final: `TARGET 15 (SKILLED)` header, `NitroElimSkilled
Target="15"` on `grid_08.xml` matching exactly, three medal icons with
`1ST`/`2ND`/`3RD`) - the four-shot sequence pins each fix in turn rather than
only the end state. Not committed (game content).

### A base-HD grid's own precedence, not settled this pass

`grid_00.xml`'s `DATA06` copy (per-difficulty `Time Trial`/`Zone`/`Speed
Lap` targets, e.g. `EasyGold Target="12000"` on `grid0_2_2`) was read
directly this pass to compare against `DATA02`'s flat copy - the same
"which archive a base-`Wipeout HD` grid actually reads" question
`oag_hd::campaign::SCREEN_ENTRY`'s own doc leaves open for the grid files.
No base-HD `Time Trial` cell was captured on RPCS3 this pass (only Fury's
own `grid8` cells were reached), so this remains unmeasured, exactly where
the archive-precedence pass before this one left it - reported, not acted
on, per this lane's own scope.

### Pointer

`Cell Selection`'s own hex click targets (`oag_ui_screens::campaign::pointer::cell_targets`)
read the same generically-parsed `Outline_x_y`/`Bg_x_y` widget positions
this section's own screenshots confirm draw correctly at their new
`DATA06`-authored offset - the geometry is shared between drawing and
hit-testing, not duplicated, so nothing here changes independently of what
the captures above already show. The existing pointer test suite (95 tests
under `oag_ui_screens::campaign`) is unchanged and green. Not independently
exercised with a live mouse click this pass - `--press right` produced no
visible navigation in a `--menu-page cell-select` capture, which reads as a
capture-tooling gap (this debug flag's own d-pad mapping on this screen, not
exercised anywhere this project's own docs confirm working) rather than a
regression, since nothing pointer-specific changed in this lane's own code.

## Wipeout HD/Fury: `Campaign Selection`, 2026-09-21

**Modelled and driven, off the disc's own XML.** The 2026-09-21 RPCS3 pass
under "Open" below found the screen exists and defaults to `Fury`, but left
its own widgets unread and its toggle to the base `Wipeout HD` campaign
unmeasured. This pass read the screen directly, confirmed the toggle on
RPCS3, and wired `oag_ui_screens::campaign::selection` + `crate::campaign_stage`
ahead of `Grid Selection` for HD only - Pulse's flow is untouched, and its
own ground-truth tests still pin a straight `RACE CAMPAIGN` -> `Grid
Selection` boot.

### Where the screen actually lives: `DATA06`, not the archive this build already reads from

`oag_hd::campaign::SCREEN_ENTRY`'s own doc already recorded two disagreeing
copies of `CellMode_Definition.xml` - `DATA02` (42,548 bytes, the one
`oag_assets::Archives::read_name`'s precedence reaches) and `DATA06` (59,361
bytes, "presumably a later build", undiffed until now. Reading both off
`hdfury-ps3-eu-dec.iso` directly (`archives.read_every_name`, the same
"choose the copy that actually carries what's needed" idiom
`oag_game::boot::load_circuit_names` already uses for the same kind of
disagreement on a different file) settles it:

- **`DATA02`'s copy has no `Campaign Selection` screen at all**, and its own
  `Grid Selection`'s `flyerlist` carries eight `<Entry IDString="BLANK">`
  placeholders rather than real grid names - consistent with being the
  pre-Fury base game's own copy.
- **`DATA06`'s copy has all four screens**: `Campaign Selection`, `Grid
  Selection` (real `<Entry String="grid0">`..`"grid7">`), `Grid Selection
  Fury` (`"grid8">`..`"grid15">`), `Cell Selection` - confirmed structurally
  (`Screens::collect` reaches all four by name off this file, including
  through the two-top-level-`<Screen>` shape `Campaign Selection` and the
  anonymous wrapper around the other three sit in) and empirically: RPCS3's
  own `TTY.log` prints `Switching Screen "Campaign Selection" to "Grid
  Selection Fury"` on this exact disc, a screen name that only exists in
  `DATA06`'s copy. **The running PS3 reads `DATA06`'s copy of this file**,
  which is measured, not chosen.
- **`DATA06`'s own `Grid Selection` (base) is otherwise widget-identical to
  `DATA02`'s** - same widget names, same positions, same sizes, diffed
  line-by-line. The only differences are two `FEGlobals->` colour
  indirections in place of `DATA02`'s literal/differently-named ones
  (`TitleColor` vs `HD_Grey`, which `crates/ui/src/menu/skin.rs`'s own doc
  already records as agreeing on this title, both `0xFF646464`; a literal
  `0xffdedede` vs `FEGlobals->HD_LightGrey`) and the real `flyerlist` entries
  noted above, which this build never draws (`y="-500"`, authored off
  screen). This pass (2026-09-21) read `Campaign Selection` and `Grid
  Selection Fury` from `DATA06` and left `Grid Selection`/`Cell Selection`
  on `DATA02` - **chosen, not measured**, on the safe side of a real, larger
  divergence in `Cell Selection` (an extra `bBg_x_y` background layer under
  the hex grid; `Target0/1/2 Image` + `Target0/1/2 Title` replaced by one
  shared `Target Title` header and per-rung `Target0/1/2 Medal` icons
  sourcing `Hexmedal_HD.gtf`; plus new `GridTopBar`/`chooserace
  Arrow`/`NextPoints Arrow`/`Track Reverse` widgets).
  **Superseded, 2026-09-27**: `hd_cell_draw_list` reads `DATA06` for both
  screens now - see "Wipeout HD/Fury: the TARGET block reads `DATA06` too"
  below for the archive-precedence argument that closed this out and what
  the divergence turned out to mean once it actually drew.

### The screen itself

`<Screen name="Campaign Selection" type="CampaignSelection">`, read via
[`oag_ui_screens::campaign::selection`](../../crates/ui-screens/src/campaign/selection.rs):

| Widget | Reads |
| --- | --- |
| `ScreenTitle` | idstring `FE_RC_SELECT` - `"CAMPAIGN SELECT"`, confirmed on an RPCS3 frame |
| a `MiniText` at `(160, 140)` | idstring `FE_CAMPSEL_MODES` - `"CAMPAIGN MODES"`, confirmed on the same frame |
| `Bracket` | `x="160" y="170" Width="1595" Height="780"`, the frame both flyers sit inside |
| `campaignList` (`List`) | idstring `FE_CAMPAIGNLIST`, two `<Entry>`s: `String="FE_RC_FURY"` then `String="FE_RC_HD"` - **Fury first**, matching the measured default. The list's own `<Values>` sits at `y="-500"`, off screen (the file's own comment on that line reads `<!-- -500 for y so it's off screen!! -->`) - that position drives the widget's internal selection state only, never meant to be drawn there. **The two entries' own names are drawn anyway**, at a chosen position - see "Drawing the two entries' own names" below. |
| `<Redirect>` | `campaignList == FE_RC_FURY -> "Grid Selection Fury"`; `== FE_RC_HD -> "Grid Selection"`; `<Default goto="To Be Done">` - a third branch that is evidence about the build (an unfinished fallback) even though nothing observed here can fire it |
| `FuryCampaignFlyerModel` / `HDCampaignFlyerModel` (`Flyer`) | `OriginX="640"`/`"1280"` - Fury left, `Wipeout HD` right, both `Src="Data\FE\Flyers\00_flyer.vex"`. **Not the per-campaign models the disc otherwise ships** (`/data/fe/flyers/fury_campaign/flyer.vex`, `/data/fe/flyers/hd_campaign/flyer.vex`) - this screen's own XML points both widgets at the same placeholder, as `Grid Selection`'s does, and the executable's `Flyer_Item` loader replaces it (`Src` is the dummy, the campaign's own folder the model). Drawn - see "The two cards". |
| `MedalImageFury`/`MedalImageHD` | `Hexmedal_HD.mip`, plus `FuryGoldMedalsMiniText`/`HDGoldMedalsMiniText` (idstring `RC_GM`, `"GOLD MEDALS"` - the same idstring `Grid Selection`'s own `Medals Title` already resolves) and `NumMedalsTextFury`/`NumMedalsTextHD` (idstring `RB_EVENT_TYPE` - a reused/generic idstring this build does not trust as content, the same "idstring is a placeholder slot, not the text" reading `Line{n}` already gets elsewhere in this module). **Closed, 2026-09-25** - see "Wipeout HD/Fury: the `GOLD MEDALS` denominator" below: RPCS3 reads `"0 / 87"` on the `Wipeout HD` side and `"0 / 80"` on `Fury`'s, and both are exactly the campaign's own total cell count, now drawn as `{earned} / {total}` by `selection::draw_list`. |

**The subtitle and both `GOLD MEDALS` labels are hand-placed, not read
through `oag_ui::screen::Screens::collect`.** All three are `<MiniText>`,
and adding a `MiniText` arm to that parser was tried first - it made this
build's own screen reachable, but a scratch survey
 found `<MiniText>` on
`MainMenu_Definition.xml`, `RaceBox_Definition.xml`,
`Additional_Definition.xml` and `RecordGrid_Definition.xml` too - collecting
it generically would have started drawing widgets on every title's every
screen this pass never measured, not only this one. Reverted; the three
positions/colours in the table above are read directly off the file and
kept as plain constants in `oag_ui_screens::campaign::selection`
(`SUBTITLE_POSITION`/`FURY_GOLD_MEDALS_LABEL_POSITION`/`HD_GOLD_MEDALS_LABEL_POSITION`),
the same "grounded in a real, measured number, not through the generic
parser" precedent `BRACKET_RECT` already sets for the `Bracket` above.

Confidence 90: every widget above is read directly off `DATA06`'s own XML,
cross-checked against an RPCS3 frame for the two visible strings
(`ScreenTitle`, the subtitle) and the medal fraction's numerator shape.

### Drawing the two entries' own names, and the selector, 2026-09-21

**Superseded 2026-09-30 for a source that draws the two flyer cards** - see
"The two cards" below: with the cards drawn, the outline and the names are not
(`draw_list`'s `cards` flag), and only the selected campaign's medal counter
is. What follows is what a source with no card still draws.

The first pass at this screen (above) left `campaignList`'s own two entries
undrawn, on the same "drives selection, never drawn" reasoning `Grid
Selection`'s own `flyerlist` genuinely earns - but that reasoning does not
hold here: `flyerlist`'s sixteen names are redundant with the grid tiles
already drawn from `Definition.xml` directly, where `campaignList`'s two
entries are the *only* text on this build's screen that says which half is
Fury and which is `Wipeout HD` at all. A player looking at the first
headless capture saw two raw ids, a bare `0`, and one `GOLD MEDALS 0` -
nothing naming either campaign and nothing marking which was selected.

**The names**: `campaignList`'s own `<Entry String="FE_RC_FURY">`/`<Entry
String="FE_RC_HD">` resolve, off `DATA06`'s own
`Data\Plugins\Languages\English\entries.xml` (confirmed directly against
`hdfury-ps3-eu-dec.iso`), to `"FURY CAMPAIGN"` and `"HD CAMPAIGN"` -
[`oag_ui_screens::campaign::selection::Campaign::entry_id`]. These are disc data, not
invented: the disc's own string table names each entry, this build had just
never drawn it. Drawn at `FURY_ENTRY_NAME_POSITION`/`HD_ENTRY_NAME_POSITION`
(`(558.75, 610)`/`(1356.25, 610)`), `Align::Centre` - **chosen, not
measured**: the list's own authored position is off screen by design (see
the widget table above), so there is no authored on-screen position to read.
Each `x` is the centre of its own half of `Bracket`'s own rect (the same
split `CampaignSelection::pointer`'s own click targets and
`selector_outline` both use), and `y` sits above the gold-medal labels,
inside the Bracket, in the space the 3D flyer card fills where one is drawn. **The first version of this fix left-aligned each name at the
gold-medal label's own `x` (755/1395)** - at that anchor `"FURY CAMPAIGN"`
runs past the Bracket's own midpoint and is cut by `selector_outline`'s own
border, caught by looking at the resulting capture rather than measured off
anything; centring on each half fixes it structurally, not by nudging a
number.

**The selector**: this screen authors no `<Image name="Selector">` at all,
unlike `Grid Selection`/`Cell Selection`'s own (`oag_ui_screens::campaign::draw`'s
`centred_selector_draw`) - the real game's own equivalent is presumably the
selected 3D flyer's own scale/emphasis (an RPCS3 frame shows the selected
card larger and centred; see the "not drawn" note above for why this build
draws neither flyer at all). With no selector widget and no flyer to make the
choice visible, [`oag_ui_screens::campaign::selection::draw_list`] draws a plain
four-sided white outline (`selector_outline`, `SELECTOR_BORDER`/`SELECTOR_COLOR`)
around the selected half of `Bracket`'s own rect, split at its own midpoint -
the same split `CampaignSelection::pointer`'s own click targets already use.
**Chosen, not measured**: a stand-in for the disc's own animation, not a
reproduction of it, so the choice is visible and the pointer has something to
hover.

**The `--menu-page` capture path resolves the same four ids the live session
does.** Before this pass, only `crate::app::session::campaign::open_campaign`
(the live path) overlaid `DATA06`'s own copy of `FE_RC_SELECT`/`FE_CAMPSEL_MODES`
onto `strings` - `crate::capture::campaign_page` (`--menu-page
campaign-select`) had no such overlay at all, so a capture showed all four
ids (title, subtitle, both entry names) as raw text where a live session
showed the title and subtitle resolved and the two entry names not yet drawn
at all. Both gaps close together: `oag_game::campaign::hd_selection_string_overlay`
is now the one place either id set is resolved (all four ids, not two), and
both `open_campaign` and `campaign_page` call it - confirmed directly against
`hdfury-ps3-eu-dec.iso`, screenshot below.

Confidence 85 for the two entry names (a direct disc-string read, not yet
cross-checked against an RPCS3 frame showing this build's own screen next to
it) and confidence 50 - **chosen, not measured** - for the selector outline's
own look, which stands in for an animation this build does not attempt to
reproduce.

### The toggle: measured on RPCS3, `right` reaches the base campaign

Three RPCS3 boots this pass, Xvfb `:77`, own `--config` copy under
a scratch directory, not kept (not committed - game content), `just
rpcs3-preflight` clean beforehand:

1. **Boot 1**: at
   `Campaign Selection` with no prior d-pad input (matching the earlier
   pass's own default-Fury finding), `left` then confirm still lands on
   `Grid Selection Fury` - consistent with `left` being a no-op at the
   list's own first entry. `right` then confirm lands on `Grid Selection`
   (the base campaign) - the first direct measurement of a path to it.
   `up`/`l1`/`r1` then confirm also land on `Grid Selection`, but this run
   never returned the list to `Fury` between attempts, so those three are
   **confounded by whatever `right` already left selected** and are not
   independent evidence of their own - see boot 3.
2. **Boot 2** (fresh boot, same script's shape): `right` then confirm lands
   on `Grid Selection` again - reproduces boot 1's own finding on a
   completely separate boot, the same two-boots-agree bar the original
   Fury-default finding was held to.
3. **Boot 3**,
   built to settle the boot-1 confound directly: `right` -> confirm ->
   `Grid Selection` -> `circle` (back, two presses needed - the first was
   dropped, matching `RACE_WALK`'s own doc comment on ~9fps dropped presses
   here) -> back at `Campaign Selection` -> confirm with **no further d-pad
   input at all** -> `Grid Selection` again, not `Fury`. The selection
   persists across a back-and-return within one boot; it is not reset on
   re-entry. This is what makes boot 1's `up`/`l1`/`r1` results
   explainable without those three being toggles of their own, and it is
   also what makes `right` itself trustworthy as *the* toggle rather than a
   coincidence of a screen that resets to a random entry.

**Confidence 85 that `right` is the toggle to the base `Wipeout HD`
campaign** (three boots, two independent reproductions of `right` and one
dedicated persistence check, all consistent, all reading the state-machine's
own `TTY.log` screen name rather than an eyeballed frame). **Confidence ~50,
not independently isolated, that `left`/`up`/`down`/`l1`/`r1` are true
no-ops rather than a second working toggle that happens to leave a two-entry
list looking unchanged** - `down`'s own no-op reading carries over from the
earlier pass, `left`'s is boot 1's own clean (unconfounded) result, but
`up`/`l1`/`r1` were only ever tested against an already-persisted selection
and would need their own boot 1-style clean run from a reset `Fury` default
to rule out being a second, redundant toggle direction.

### What is modelled, and what is not

[`oag_ui_screens::campaign::selection::CampaignSelection`](../../crates/ui-screens/src/campaign/selection.rs)
is a flat two-entry list - `Fury` then `Hd`, matching `campaignList`'s own
document order and the measured default - stepped by `left`/`right` (pad) or
a click on one of two invented halves of the screen's own `Bracket` rect
(left half Fury, right half `Wipeout HD`, the same "grounded in a real rect,
not a free-standing invention" idiom `oag_ui_screens::campaign::hd::hd_grid_targets`
already uses for `Grid Selection`'s own confirm region) - two-tap, hover
selects and a second click on the already-selected half confirms, the same
idiom every other campaign screen in this crate uses. `Up`/`down` are left
unbound pending the confidence-~50 question above rather than guessed at.

Confirming opens `Grid Selection` (`Wipeout HD`, `grid0`..`grid7`) or `Grid
Selection Fury` (`grid8`..`grid15`) - `crate::campaign_stage::CampaignStage`
slices the sixteen grids [`read_grids`](../../crates/game/src/campaign.rs)
already reads whole at `grid0`/`grid8`, the same split
`crates/hd/src/campaign.rs`'s own module doc already documents by grid-name
convention, not a new measurement. `Back` on either `Grid Selection` screen
now returns to `Campaign Selection` rather than closing the campaign outright
- the previous, pre-this-pass behaviour, kept for Pulse and Omega (neither
ever builds a `Selection` screen, so their own `Back` still closes the
campaign the way it always has - `crates/ui-screens/src/campaign/tests.rs` pins both
titles' own flows).

**Drawn since 2026-09-30**: both `Flyer` widgets - see "The two cards". Not
drawn: the medal fraction's own denominator (see the widget table above), the
cards' reflection, glow and light, and the cards' own animation on a selection
change.

### The card's clock, 2026-11-19 (`hd-grid-card-phase`)

The arrows and layers of a Fury card slide on the card's own clock, and no two grabs of the original share it, so the pair `hd/menu-grid-select`
swung with the moment of the grab (two grabs of the original alone differ by 3.7 mean grey on average over seven, 0.1 to 6.6; ours at the chosen
3.0 s scored 5.6 to 8.2 against them). **Law** (`flyer-item.md`, confidence 80): `Flyer_Item`'s render keeps the front model's time in `[3, 6)` s,
a loop of 3 s; each node samples its keys at the clock modulo its own `LoopEnd` (4.0 on Fury), which `Model::sample_anim_nodes` already does.
**Ours**: `Flyers::card_seconds` (default `SETTLED_SECONDS`, 3.0) is read when a card is first drawn (`Pending::build`), and `--menu-model-seconds` sets
it on `grid-select`/`cell-select`. A card is a static picture in play: **the live loop is open** (the card's clip against its outline changes the
triangles every frame, so it needs the card's GPU geometry rewritten per frame, not a re-bake of a cached `Preview`).
**The pair**: `scripts/hd_flyer_clock.py` reads the clock out of RAM with the game stopped through the grab (`Debugger` on the `serve` proxy, a
`PAUSE_FLUSH_S` wait for the RSX) and `rpcs3-hd-menu-pair.py` records `original.card_seconds` and passes the flag. The grab's picture is 0.07 s
(4 frames) older than RAM: **fitted** on four paused grabs (the whole-frame minimum at -0.08, -0.06, -0.08, -0.06 from the clock), not derived.
Unpaused, a grab takes 0.1 to 0.35 s and the clock moves through it: the minimum fell at -0.03 to -0.05 and once at +0.04.
**Result** (whole-pair mean grey, ours at the original's clock less 0.07, against ours at 3.0): paused grabs 2.23, 2.53, 2.41, 4.83 and 2.86 (the
script-made pair; 3.0 s gives 6.08 and 6.65 on the two measured), unpaused grabs 2.40, 2.21, 2.54, 3.10, 4.06, 2.53 and 2.56 (lag 0.04; 3.0 s gives
5.6 to 8.2). **Not closed**: near a clock of 5.6 the card flashes its big hooked arrows for about 0.05 s and ours matches only at that exact
second (a 0.05 s step either way scores 6.7), so one grab in three or four lands on it wrong (4.83 above); the five glitch textures stay hidden
(`UNREAD_EFFECTS`).

**Pinned** (`hd_flyer_ground_truth`, 2026-11-19): a load builds no card (`Flyers::waiting_len` 16, `builds` 0); thirty frames of one grid build its
card once and draw it identically, a second grid builds one more, and going back builds none (the live menu's browse path is the same `draw` with
`card_seconds` at its default; no scripted front-end walk reaches Grid Selection headless, so the live path is covered at that call, not by a menu
walk). `09_blitzed` at 3.0 s differs from 4.5 s by 81009 bytes of a 1280x720 scene layer, no flag is the 3.0 s picture, and the same holds through
`oag-game --menu-page grid-select --menu-model-seconds`. **A bug the pins found**: nothing wrapped the clock, so `--menu-model-seconds 6.5` drew a
card the original never shows. `flyer::card_clock` now takes a clock at or past 6.0 round into `[3, 6)` (6.5 draws as 3.5, which is not the raw 6.5 and
not 2.5); it is the identity on 3.0, so the default picture is unchanged. The wrap uses the period of the constructor's two floats (3 s), which is
what the render function's single subtraction settles to; a clock below 3.0 passes through.

### The two cards, 2026-09-30

`FuryCampaignFlyerModel` and `HDCampaignFlyerModel` draw the two flyers the
disc ships for them (`Data/FE/Flyers/fury_campaign/flyer.vex` and
`hd_campaign/flyer.vex`), through the same flat-card path `Grid Selection`'s
sixteen use ("What a card is" in "The flyer behind `Grid Selection`"), each
seen through its own camera (both at 12 units, `+0x1c` `1.0833`).

**The widgets' own numbers place them, with `orthoScale` as a scale on
everything**: a card stands `z / orthoScale` in front of the camera (`70 /
0.75 = 93.3` units, at the same vertical field of view of 1.0 rad), its pivot
is `RotationCentreOffsetX / orthoScale` (`-40` on Fury's, `+40` on `HD`'s) and
its `x` and `y` scale the same way. `oag_game::flyer::campaign_pose` computes
the pose:

- **Face on**, `RotY` `0`: centre `(0, -11.1, -93.3)`. The `-11.1` is the
  widget's `y="-33.3"` over `0.75` (`-44.4`) plus half the card's height
  (`33.3`): the placeholder's `cardShape` runs from `0` up by `66.6`, and `y`
  is what centres it - so `Grid Selection`'s `y="-33.3"` is the same fact, and
  its fitted `ty` of `0` agrees. Measured on RPCS3, the selected Fury card is
  centred on `OriginX` (`639.4` against `640`), `212` down from the top and
  `93.4` units away by its height (`710` pixels for `66.6` units at 1.0 rad).
- **Turned**, `RotY` `+-0.6`: the card swings about its pivot, which puts it
  22.6 units farther back and 7.0 units toward its pivot. Measured, `HD`'s
  left edge sits at authored column 1105 with Fury selected, where the
  authored numbers put it within 40.

That the selected card is the one with `RotY` `0` is what the screen's setup writes
([campaign-selection.md](../ghidra/functions/ps4-omega-eu/campaign-selection.md), "HD/Fury"; confidence 85),
and two RPCS3 frames show it. **Chosen, not measured**: that
the composition is a pivot turn with the model moved after it; and
`CAMPAIGN_STRETCH`, `1.048`. The cards stand 800 by 710 authored pixels
(aspect 1.13) where the camera says 1.083, and the wordmark on Fury's is 5
percent wider than the camera's aspect makes it, so the picture is stretched
rather than shown wider. The window (`FURY_WINDOW`, 0.321) is Fury's: it
matches `hd_campaign`'s own geometry at 0.319.

**The unfocused card is dimmed, 2026-10-27 (`hd-campaign-card-dim`).** `CampaignSelection`'s update
(`0x00214238`, in `/hdfury/EBOOT-ps3-hdfury-eu.elf`) reads `campaignList`'s value every frame and calls the
widget colour setter (`0x001d33f0`) with `0xffffffff` on the card of the focused entry and `0xff505050` on the
other (confidence 85). The setter stores the colour at `+0xd4` and as four floats at `+0xf0..+0xfc` (each byte
times a global scale) and binds them as a material instance parameter, so the card's texels are multiplied by
it (confidence 60: the consuming shader is unread). The same update moves the cards' pose by a linear approach
(`0x002137c0`, six floats per card toward their target, speed `|delta|` times a global, settled when all are
within `DAT_008afd50`), which is the swing between the two selections; the colour is written in one step
there, with no ramp in this function (play shows the dimming animating too, so a ramp may sit in
the material or the setter's callee `0x002c32c8`; not read). The authored `<Flyer>` widgets carry no colour
attribute, so nothing is playable from the XML: this is code.
On the frame the factor on the card's texels is **not** `80 / 255`: medians over the panel (white texel) and the
teal stripe give one factor on both, `(0.596, 0.596, 0.541)`, a pure multiply with no offset (about 1.9 times
`0x50` and warm on blue; presumably the lit material's light, as on Fury's grid cards). **Chosen, fitted, no
score**: `UNFOCUSED_TINT.front`. The reflection under the card follows `0x50 / 255` itself (`UNFOCUSED_TINT.mirror`,
about half the picture's factor, measured on the frame; Fury's focused reflection matches ours undimmed).
`Show::tint` carries it, set by `selection_shows` from the selection, and `Preview::set_tint` rewrites the
vertex colours when it changes, so it swaps with the selection. Only the `HD` card is fitted: every original frame
has Fury selected, so Fury's unfocused look (the same factor is applied) is **unverified**.
Pair `hd/menu-campaign-select` (mean absolute grey difference): whole frame 28.2 to 9.4; the `HD` card box
`(1100,220,580,700)` 101.6 to 16.9; its reflection `(1100,900,580,180)` 53.0 to 9.6; Fury's box `(240,215,800,710)`
9.4 to 8.6.
**The swing is wired, 2026-10-27.** `0x00214238` calls `0x002137c0` each frame, which moves the widget's six placement
floats (`+0xac..+0xc0`) toward the target state's by `dt * rate`; on a selection change the rate is set to
`|current - target| * 5.0` (the literal at `0x008afdb4`), so every swing takes `0.2` s at constant speed, and a value
within `0.05` (`0x008afd50`) of its target is set to it (confidence 85). Only `RotY` differs between the two authored
states, so `oag_game::flyer::CardSwing` animates the yaw alone and `campaign_pose_at` redoes the pivot composition each
frame; `CampaignStage::tick_cards` steps it from `MenuStage::tick`, and `--menu-page` stills draw it settled. The colour
write (`0x001d33f0`, then `0x002c32c8` down the card's nodes) has no ramp in these functions, so the tint changes at once
here; play shows the dimming animating on the original, which would sit in a callee of `0x002c32c8`
(`0x00685f38`, unread). Not watched live: the unit test steps the swing at 60 Hz (12 frames), no windowed session was run.
**Which card stands in front, 2026-12-30.** Each card is drawn with a depth buffer of its own and its see-through layers
write none, so the order they are drawn in decides. It was the list's, which put Omega's Fury card over the nearer `HD` one
and, during a swing, a card over the one it was passing behind. `oag_game::flyer::order` now sorts them by distance for each
stretch of the screen between the upright lines where two cards pass through each other, so the picture is right at every
moment of the swing. HD's two cards never overlap at rest and go through the same order.
**Omega: checked, applies, not wired.** Omega's executable (`/omega/eboot-ps4-omega-eu.bin`) carries the same
`HDCampaignFlyerModel`/`FuryCampaignFlyerModel` strings plus `2048CampaignFlyerModel`, and `mov esi, 0xff505050`
five times in each of `FUN_0151fb60` and `FUN_01520a10` (not decompiled to say which is the screen's update, so
confidence 55 that it is the same dimming). Drawn on Omega since 2026-11-05 ("Omega: `Campaign Selection`" below).

`selection_shows` gives both cards to `flyer::render_list`, between the
backdrop and the widgets, and `--menu-page campaign-select@1` selects `HD`.
The selected campaign's `GOLD MEDALS` counter is the only one drawn (an RPCS3
frame with Fury selected has none beside `HD`'s turned card, and one with `HD`
selected none beside Fury's).

Pinned on the disc by `campaign_selections_cards_land_where_rpcs3_shows_them`
in `crates/game/tests/hd_flyer_ground_truth.rs` (both selections, against the
measured columns), and by `oag_ui_screens::campaign::selection`'s tests for the stand-ins
and counters. Evidence: RPCS3 `campaign-settled-a`/`-b` and `campaign-right` in
a scratch directory, not kept; ours and the comparisons
`cmp-cs-sel0.png`, `cmp-cs-sel1.png`.

#### The counters and the medal

Read on both titles, 2026-12-30 ([campaign-selection.md](../ghidra/functions/ps4-omega-eu/campaign-selection.md)):
the medal image beside a count is a `61` px square of its atlas, which the screen's code picks and the widget does not
author, so the whole atlas would draw without it. `oag_game::campaign` crops the resting frame of the gold row, which is the
first of its block on HD and the last on Omega (`oag_title`'s medal rows). A counter, with its medal and label, shows only for
the chosen campaign and only once the cards have settled (`selection::Cards`). On Omega the shield behind the rank
number is an image with no name, tied to the 2048 entry by its picture's name.
The number in the shield is the screen's one `vertalign="middle"` text; how far its line is raised (`RANK_RAISE`) is
**chosen, not measured**. The label over Fury's count is authored black on that card's dark red and is hard to read on the original too.
**Open**: the medal's turn (sixteen frames in every forty-eight) and its step through the difficulties are not played.

### Verification

- Headless `--menu-page campaign-select` against `hdfury-ps3-eu-dec.iso`,
  `--size 1920x1080` (before 2026-09-30; now the two cards, see "The two
  cards"): draws the screen's own title, subtitle, both entries'
  own names (`"FURY CAMPAIGN"`/`"HD CAMPAIGN"`), a white selector outline
  around the default-selected `Fury` half, and both campaigns' `GOLD MEDALS`
  reading - `Fury`'s own label is genuinely invisible (black text on black
  background, the disc's own authored colour, presumably legible against the
  undrawn flyer card in the real game; `Wipeout HD`'s own label is
  `FEGlobals->HD_Grey` and visible), each entry name centred in its own half
  of the Bracket rather than cut by the selector border. Screenshot:
  `campaign-select-v5.png`, not committed
  (`v4` was the left-aligned version the advisor caught, kept alongside it
  for the before/after).
  Command:
  ```sh
  cargo run -p oag-game -- data/images/hdfury-ps3-eu-dec.iso \
    --menu-page campaign-select --size 1920x1080 \
    --screenshot /tmp/campaign-select.png
  ```
  **The disc path is a positional `[SOURCE]`, not `--race <path>`** - `--race`
  is a bare flag ("skip the front end and go straight to a ship on a track")
  and combining it with `--menu-page` here launches the default race instead
  of drawing the still, the same trap `--screenshot --press cross --until`
  fell into below for a different reason.
- **Closed 2026-09-28** - see "Wipeout HD/Fury: walked live, end to end,
  2026-09-28" below. What follows is the earlier attempt's record.
  **A live, interactive walk (`Main Menu` -> `RACE CAMPAIGN` -> click a
  campaign -> `Grid Selection`/`Grid Selection Fury` -> `Cell Selection`) was
  attempted and not completed this pass** - left open, see below. Two
  approaches were tried, both under Xvfb `:93`:
  - `xdotool` mouse/keyboard against a windowed `cargo run`, with an
    explicit `XSetInputFocus` (python-xlib) beyond `xdotool
    windowfocus`/`windowactivate` - the same fix `docs/architecture/menus.md`'s
    own 2026-08-19 finding needed. `XGetInputFocus` confirmed the right
    window held focus, but a `std::fs::write` sentinel placed at the top of
    `Session::open_campaign` (the live handler `RACE CAMPAIGN`'s own action
    fires) never appeared on disk across several tries, meaning the
    synthetic key never actually reached the app's own input handling
    despite X reporting the correct window focused - a deeper winit/Xvfb
    input-delivery gap than the focus fix alone, not chased further.
  - `--screenshot --press cross --until "Team Selection"` (headless,
    no X11 at all): this does **not** test menu navigation the way it looks
    like it would - a `--screenshot` capture with no `--menu-page` reaches
    the boot chain's own `"Launch Game"` state in 3 ticks and launches
    **this build's own hard-coded default race** from there
    (`talons_junction`, logged as `"Wipeout HD's own default"`), the same
    "spends what is left of the ticks on the race the front end hands off
    to" behaviour `--ticks`'s own `--help` text names - it never touches
    `Main Menu`'s own row list at all, so `--press`/`--until` here proved
    nothing about `RACE CAMPAIGN` specifically. The same `open_campaign`
    sentinel confirmed this: absent here too.
  - Both attempts' own sentinel/log evidence is in
    a scratch directory, not kept and `cascade-full.log`,
    not committed. **Left for whoever next has a working interactive Xvfb
    setup** - the headless `--menu-page` capture above and the RPCS3
    measurements are what this pass leans on instead, and neither exercises
    `crate::app::session::campaign::open_campaign`/`CampaignStage`'s own
    live wiring end to end. Everything downstream of `open_campaign`
    (`handle_campaign`'s new `Screen::Selection` arms,
    `CampaignStage::open_grid_selection`/`open_selection`) is proven only by
    `crates/ui-screens/src/campaign/selection/tests.rs`'s own model-level tests and
    by reading the code, not by a running session.
- `crates/hd/tests/campaign_selection_ground_truth.rs` (new, `#[ignore]`d,
  needs `data/images/`, checked as raw text rather than through
  `oag_ui::screen::Screens` to avoid a dev-dependency cycle - that crate
  already depends on `oag-hd`): pins `DATA02`'s own copy has neither new
  screen, `DATA06`'s own copy carries all four in document order,
  `campaignList`'s two entries read `FE_RC_FURY` before `FE_RC_HD`, and
  `Grid Selection`/`Grid Selection Fury`'s own `flyerlist` grid names match
  the 0/8 and 8/16 split `oag_hd::campaign::HD_GRID_RANGE`/`FURY_GRID_RANGE`
  and `crate::campaign_stage` assume.
- `crates/ui-screens/src/campaign/selection/tests.rs` (new): the model's own
  stepping/confirm/pointer behaviour against a synthetic fixture, the same
  shape `crates/ui-screens/src/campaign/tests.rs` already gives `GridSelection`.

## The tip ticker, the Confirm/Back legend, `Cell Help` and a podium, 2026-09-21

**All four close this pass, live-driven under Xvfb `:91` with `xdotool` on
`pulse-psp-usa.chd`, not only `--menu-page`.** The mechanism the ticker and
the footer legend both needed turned out to be the same gap: `Skin.xml`'s
`<NavigationController>`/`<TextInfo>`, on `FE Screen`, both entirely
unrecognised by `oag_ui::screen::Screens::collect_widgets` (`_ => {}` drops
the tag and every child) and unreachable through the per-screen widget model
even if the tag were parsed - a `NavigationController` picks *per screen*
which prompts to show, and the ticker's own `TextInfo type="bar"` is two
alternating text buffers sharing one clip viewport, neither of which any
named `Screen` carries as a fact. `oag_ui_screens::campaign::footer` (new module)
reads both directly off the raw parsed tree instead - see its own module doc.

- **The ticker.** `TickerLayout::read` finds `<Viewport
  name="TextInfoIsAlwaysLast" OffsetX="85" OffsetY="235">` (`width="370"
  height="32"`) and the `type="bar"` `TextInfo` inside it; `ticker_draw` is a
  stateless continuous scroll over whatever tips the caller supplies, at
  [`crate::anim::MARQUEE_SPEED`] (60px/s) - **chosen, not measured**: no
  PPSSPP capture in this pass isolated two frames a known tick count apart
  with the ticker moving, so the speed reuses this project's own existing
  scrolling-text rate as the nearest precedent rather than a number invented
  from nothing. **Superseded 2026-11-19**: the speed is the original's (1 pixel an update, 60 px/s) and the content is the disc's own `PI_News` draw over
lifetime statistics, `docs/tools/compare-page.md`, "`menu-team`"; what follows is the 2026-09-21 reading. **Content is never invented**: `NewsItemBarText1`/`2` carry
  no `idstring` and no literal `string` on disc - populated at runtime by a
  mechanism this build does not have - so `oag_game::records::ticker_tips`
  (moved there 2026-09-27 so `MenuStage`'s own ordinary-menu ticker and
  `capture::menu_page`'s `--menu-page` still could read the identical
  rotation `CampaignStage::ticker_tips` used to keep to itself) only
  rotates the `TKR_NO*` family (no `%d`/`%s`/`%.2f` template), five of the
  seven gated on whether `oag_records::Store` carries any row for that
  mode (a real, save-backed "have I raced this yet"), and `TKR_NOTOURN`/
  `TKR_NOHH` shown unconditionally since neither mode ever launches in this
  engine at all. The sibling `type="tag"` `TextInfo` (`NewsItemTagText`,
  fixed at `(30, 235)`) draws nothing, for the identical reason: no idstring,
  no literal string, nothing honest to show. **Confirmed live**: a fresh
  profile's ticker read `"YOU'VE NOT TAKEN PART IN ANY TOURNAMENTS SO
  FAR..."` on `Grid Selection` and `"...YOU HAVEN'T TRIED OUT ANY H[EAD TO
  HEAD RACES]"` on `Cell Selection`, both mid-scroll, matching the disc's own
  `TKR_NOTOURN`/`TKR_NOHH` text exactly.
- **This section corrects this page's own `## Open` entry above**: the
  tip actually captured live on PPSSPP, `"Why don't you try out the Speed
  Lap events?"`, is `TKR_NOSL` - read directly off `PI000/entries.xml`
  (`Data\Plugins\PI000\entries.xml`, the EU disc's English table) - not
  `TKR_NOTOURN` as this page previously named it. `TKR_NOTOURN`'s own text
  is `"You've not taken part in any Tournaments so far - why not give them a
  try in Racebox?"`, a different string; the earlier reading appears to have
  matched the two ids by theme rather than by content. `TKR_NOZONE`/
  `TKR_SONGS`/`TKR_DIST` were correct.
- **`Confirm`/`Back`.** `NavigationLegend::read` finds
  `<NavigationController name="NavigationController">`'s four `Text`
  children (`ControlTextConfirmButton`/`Confirm`/`BackButton`/`Back`) and
  resolves their idstrings - `FE_CONFIRM_BUTTON`/`FE_BACK_BUTTON` are `"ε"`/
  `"γ"`, small-font glyphs for the cross/circle buttons, the same
  private-glyph idiom `Cell Selection`'s own `HELP`/`CHANGE DIFFICULTY` row
  already draws with a literal `β`/`δ` baked into the XML instead of an
  idstring. Drawn unconditionally on `Cell Selection` - the one screen this
  build shows them on, since that is the one screen the 2026-09-14 PPSSPP
  pass measured wanting them; the original's own per-screen gate on which
  prompts a `NavigationController` shows was not traced. **Confirmed live**:
  `ⓧ CONFIRM  Ⓞ BACK` now draws beside `△ HELP  □ CHANGE DIFFICULTY`,
  matching `cell-selection-grid0-default-cell.png` widget for widget.
- **`Cell Help`'s overlay now draws**, as a **static** panel - `Main Help`/
  `Speed Class Help`/`Event Help` (`MSC_HELP_RC_CS`/`MSC_LOAD_VENOM`/
  `MSC_EVENT_SR`, already-resolved `screen.texts` on the `Cell Help` screen
  `Layout::read` reaches the same way it reaches `Cell Selection`'s own) at
  their own authored positions, no `Viewport`/`Animation` scroll timeline
  scripted - the honest step this page's own `Open` entry already named.
  `Speed Class Help`/`Event Help` are the disc's own literal authored text
  regardless of the cell actually selected: no per-cell substitution for
  either idstring is traced.
- **Line5 (`Cell_SavedRecord`) now draws** for Time Trial (`best_total_ticks`)
  and Speed Lap (`best_lap_ticks`), read off the general per-track/mode/class
  `oag_records::Store` - a campaign race already folds into that same
  table, keyed by the cell's own track/mode/class, so it is the closest
  honest reading of "this cell's own saved best" without a new per-cell
  store. **Confirmed live**: the Time Trial attempt below (`2:10.48`, no
  medal) reappeared on `Line5` when the same cell's own panel was reopened.
  **`Line8` stays blank on purpose**: it authors the identical
  `OffsetX="260" OffsetY="180"` `Target0` sits at, so drawing it whenever
  `targets_visible` would overlap that row outright, and nothing traces what
  the original shows there instead. `Race`/`Zone`/`Elimination` also answer
  `None` on `Line5`: `Race`'s own record is a position, not a time, and
  `Zone`/`Elimination` have no raw zone/kill count anywhere in
  `oag_records::Record` to read at all - a real gap, not one this pass
  closed.
- **The podium walk closes**, resolving this page's own `Open` entry below
  about `Line6`/`Line7` never being seen reading a real medal: with a
  worktree-local `[ai] difficulty = "novice"` (never committed - opponents
  only; `--autopilot-skill` governs the flown craft independently and does
  not need it), `cargo run -p oag-game -- --autopilot --autopilot-skill ace`
  navigated `RACE CAMPAIGN` -> `GRID 1` -> `grid0_3_1` (`Single Race`,
  `03_Track`/Moa Therma White, `Locked="false"`) -> `Team Selection` -> the
  autopilot finished **1st of 8** at `2:16.03` (`results-*` not captured
  separately, see `PODIUM-line6-line7-gold-medal.png`). Back on `Cell
  Selection`, `grid0_3_1`'s own panel now reads `Points 3/3` / `Best Gold`,
  the tier's own hex tints gold on `Grid Selection` (`Gold medals 01/08`,
  `Total points 003/024`), and both hex-adjacent neighbours
  (`grid0_2_1`/`grid0_4_1` in this build's own two-column zigzag) lost their
  lock glyphs - the six-neighbour unlock rule, confirmed live for the first
  time this pass rather than only against the glyph predicate's own unit
  tests. **A different cell was attempted first and did not podium**:
  `grid0_3_2` (`Time Trial`, gold `1:55.00`) finished `2:10.48` at
  `--autopilot-skill ace` with `[ai] difficulty` irrelevant (no opponents) -
  close but over even the bronze target (`2:03.00`), left as a genuine miss
  rather than retried past this pass's own time budget; its own attempt is
  what now reads back through the new `Line5` above.

None of this was captured against a live PPSSPP frame this pass - the
ticker's own scroll speed, the `NavigationController`'s per-screen gate and
`Cell Help`'s own animation timeline are all still open at PPSSPP, only
closed against this build's own picture and behaviour.

### Two defects, found by comparing this pass's own capture against `cellselect-grid0_3_2.png` directly, fixed same day

The section above closed against this build's own live behaviour, not the
reference frame - side by side, `PODIUM-line6-line7-gold-medal.png` showed
two things a player sees at once that neither `oag-ui`'s own tests nor a
solo look at the new draw caught:

1. **The ticker bled past its own viewport.** `TickerLayout::read`'s
   `[85, 235, 370, 32]` was read correctly but never enforced - `ticker_draw`
   drew unclipped, so its text ran from screen `x=0` straight across the
   pilot-tag tab on `Cell Selection`'s own footer. Fixed by routing the
   ticker's own `Draw::Text` through `Renderer::render_with`'s existing
   `clip: Option<(usize, f32, f32)>` - the same mechanism
   `crate::marquee`'s row-value scroll already clips itself with, keyed on
   the draw's own index in the *flattened* list rather than on `y`.
   `ticker_draw` now returns at most one `Draw` (`Option<Draw>`, not
   `Vec<Draw>`) rather than up to two - the earlier double-copy trick for a
   seamless wrap only works unclipped, so the honest trade is a brief,
   real gap at each wrap instead of a seam this build cannot clip away
   (see `oag_ui_screens::campaign::footer::ticker_draw`'s own doc). Confirmed live,
   `crop-ticker-left.png`: the text now cuts
   cleanly at the tab's own edge.
2. **`Confirm` ran into both button glyphs beside it.** *(Superseded,
   2026-10-29.)* While the menu face drew wider than the original's,
   `NavigationLegend` right-aligned `Confirm` to the back glyph and shrank
   it to fit (chosen, not measured). The face now matches the original's
   word widths pixel for pixel, so the workaround only made `Confirm` 34 px
   wide where the original's is 40 (PSP `Cell Selection` pair, x 375-408
   against 369-408) and is gone: `Confirm` draws left-aligned at its
   authored `x="368"` at scale 1.0, ending at x 408 against the back
   glyph's 415 (``pulses_confirm_keeps_its_authored_x_and_full_scale`).

**Not fixed, and now written down rather than silently left**: neither
defect's *root cause* is reachable from this crate. This build loads
exactly one font atlas for the whole menu/campaign path
(`shell.title_font`/`shell.menu_font`, the boot log's own "menu font
`Pulse_20.fnt` (role `menu`): line height 22") and `"default"`/`"small"`
are multipliers on that one atlas, not switches to a genuinely different,
compact, mixed-case face - `Draw::FacedText`'s own `role` is not even
checked against anything (`crates/game/src/render.rs`'s own comment: "the
role is what chose which atlas `set_face_atlas` loaded... nothing here
re-checks it against `role`"), and the one alternate atlas that ever loads
is the `Title` role, not a body face. Two consequences, both left open:

- ~~Every label on this screen still renders upper-case~~ **Fixed
  2026-09-21**, once the atlas this note itself said was missing landed
  (`crates/ui-screens/src/shell/fonts.rs`'s `face_atlas_slot`, a separate lane's
  own work): `oag_ui_screens::campaign::draw::text_draw` now picks
  `Draw::FacedText` over the plain `Draw::Text` this note describes
  whenever `text.font` names `"default"` - `super::footer::face_role`,
  the identical check `NavigationLegend::draw` already made for
  `Confirm`/`Back`, now shared rather than duplicated. `Speed
  class`/`Line1`..`8`/`Title`/`Track Line` all author `font="default"`, so
  every one of them picks the real face up automatically, no per-label
  change needed. Confirmed live,
  `pulse-cellselect-after-facerouting.png`
  (`pulse-psp-eu.chd`, French: `Catégorie`/`Tours`/`Armes`/`Points`/
  `Meilleur` all read mixed-case where they read upper-case before).
- ~~`AI difficulty (Medium)` reads `CHANGE DIFFICULTY`~~ - **fixed,
  `pulse-cellsel` lane, 2026-09-28.** `CellSelection_Update`
  (`0x088d6430`, decompiled and named this pass) rebuilds `DifficultyButton`'s
  text every frame with `sprintf("%s (%s)", resolve("RB_AI_DIF"),
  resolve(rung))` - `oag_ui_screens::campaign::draw::difficulty_button_line`
  reproduces it exactly, matching `data/reference/psp-campaign-screens/
  cell-selection-difficulty-hard.png`'s own `"AI difficulty (Hard)"` digit
  for digit (rung word for rung word). See
  `docs/ghidra/functions/psp-pulse-usa/race-campaign.md`'s "The
  `DifficultyRC` persisted rung and Cell Selection's own square button"
  section.

### The same unclipped-ticker defect recurred in a new capture path, 2026-09-27

**`pulse-menu-ticker` lane, wiring the ordinary menus' own footer ticker
(`MenuStage`, not `CampaignStage`).** `crate::app::menu_stage::footer` copied
this page's own 2026-09-21 fix correctly for the *live* session
(`footer::resolve_clip` mirrors `CampaignStage::ticker_clip_bounds`'s call
site exactly), but `crate::capture::menu_page` - the `--menu-page main` still
this lane also added, so a player-facing render could be judged by eye rather
than only by test - never got it: it called `Renderer::render` with a bare
`None` clip, a line inherited unchanged from before either page's ticker
existed ("a capture is one static frame with no `MenuStage` clock behind it,
so there is nothing here for a value marquee to be mid-scroll of"). That
comment was true until this lane gave the still a second scrolling thing to
draw and did not give it a second clip. Confirmed by screenshot before the
fix (`psp-eu-main-before-clip-fix.png`,
`ps2-eu-main-before-clip-fix.png`): the German `TKR_NOTOURN` text ran off the
right edge of the frame on PSP and past its own bar on PS2. `Cell Selection`'s
own still (`crate::capture::campaign_page`) never hit this because its
`static_footer_overlay` draws the ticker with `tips = &[]` - an honest empty
rotation, not a clip - so the bug had no text to be visible with there.

Fixed the same way this page's own 2026-09-21 fix did: `menu_page` now
returns `(Vec<Draw>, TickerClip)` (`TickerClip = Option<(usize, f32, f32)>`),
finding the ticker draw's index by equality after the page's own layers
flatten - the identical `position`-after-`flatten` idiom `MenuStage::render`
uses for the Race Campaign's own grid/cell screens - rather than a hand-
tracked index a later `.extend()` could invalidate. `capture::run` threads it
through to `renderer.render`'s own `clip` parameter. Confirmed live,
`psp-eu-main.png`/`ps2-eu-main.png`: the
text now cuts cleanly at each platform's own viewport edge (PSP
`[85, 235, 370, 32]`; PS2 `[113, 392, 493, 53]`, its own front-end root's own
grid, not a scaled copy of the PSP's). Also confirmed scrolling (not just
positioned correctly) via a temporary, reverted-before-commit env-var probe
on `ticker_draw`'s `elapsed` argument, since `--menu-page` runs no clock of
its own: `psp-eu-main-t0.0.png`/`-t1.0.png`/`-t2.5.png` show the same German
sentence sliding left at the documented 60px/s. The first pass through this
probe only exercised the right edge (`elapsed = 0` starts the text flush
against the viewport's own left edge); re-shot at `elapsed = 1.0`/`2.5` after
the fix confirms the left edge clips exactly as cleanly - `push_text`'s own
`clip: Option<(f32, f32)>` trims a glyph's `rect`/`uv` on whichever side it
straddles, not only the right, and `ps2-eu-main-t2.5.png` confirms the same
on PS2's own wider viewport.

**Lesson for whoever adds a third scrolling-text draw to a still capture**:
`Renderer::render`'s `clip` is one slot, shared by whichever of the value
marquee, a `MenuStage` ticker or a `CampaignStage` ticker wants it on a given
frame - a fresh capture call site that draws unclipped text starts from
`None` by default, and nothing except a side-by-side screenshot against the
real viewport catches the omission, since `oag_ui_screens::campaign::footer`'s own
unit tests only check the *draw*, never how a caller clips it.

## Where the cursor lives: one shared slot, measured 2026-10-02

`pulse-cursor-live` lane. PPSSPP v1.20.4 (SDL, software renderer, muted), Xvfb, `pulse-psp-usa.chd`, two
boots. The cursor is read as raw state, not only from a picture: a breakpoint at `CellSelection_Update`
(`0x088d6430`) reads the screen object (`a0`, `0x08d73170` on every read, so the same object throughout), its
selected-cell pointer at `+0xdc`, and that cell's name (the pointer at `cell+0x74`). Screenshots under
a scratch directory, not kept (gitignored).

**Falsifier written before the first capture.** The decompile
([`CellSelection_OnEnter`](../ghidra/functions/psp-pulse-usa/race-campaign.md#where-cell-selection-keeps-its-cursor-across-a-back-out-2026-10-02-pulse-loyaltybar))
predicts one `(x, y)` slot shared by every grid. If instead the cursor were per-grid (what this build did), or reset on
entry, a second grid would land on its own remembered cell or its first-unlocked default. The obvious walk
("`grid0_3_2`, then enter `grid1`") cannot tell those apart if the new grid's `(3, 2)` is locked, so the cell
definitions were read first: `grid0` and `grid1` both author `_3_1` and `_3_2` with `Locked="false"` (and
`grid0`'s and `grid1`'s first-unlocked default is `_3_1` in both), so `(3, 2)` into `grid1` separates "shared slot"
(`grid1_3_2`) from "default" (`grid1_3_1`), and the reverse walk separates "shared" from "per-grid".

**Precondition (a poke, not the game's own path).** A fresh profile has only `grid0` unlocked, and a confirm on a
locked tier does nothing. `grid1`'s `PI_Grid` was found by searching for the pointer to its name string (`grid1`
at `0x08d09100`, held at `+0x74` of the object at `0x08f609e0`; `+0xa0` = `Locked` = 1, `+0xa4` = `RequiredPoints`
= 16) and its `Locked` byte written to 0 from `Main Menu`, before entering `Grid Selection`. After that `grid1` opens
normally. Addresses were identical on both boots.

| # | Boot | Walk | Read | Shared slot predicts | Per-grid / default predicts |
| --- | --- | --- | --- | --- | --- |
| A | 1 | `grid0`: default `3_1`, `down` to `3_2`; back to `Grid Selection`; enter `grid1` | **`grid1_3_2`** | `grid1_3_2` | `grid1_3_1` (default) |
| B1 | 1 | in `grid1` `up` to `3_1`; back; enter `grid0` | **`grid0_3_1`** | `grid0_3_1` | `grid0_3_2` (per-grid memory) |
| R2 | 2 | fresh boot: `grid0` `3_1` -> `3_2`; **leave to `Main Menu`**; `RACE CAMPAIGN`; enter `grid1` | **`grid1_3_2`** | `grid1_3_2` | `grid1_3_1` |
| R2-3 | 2 | in `grid1` `up` to `3_1`; back; enter `grid0` | **`grid0_3_1`** | `grid0_3_1` | `grid0_3_2` |

**Result: the shared-slot reading holds, the per-grid memory is falsified.** A cursor left on `(3, 2)` in `grid0` is on
`grid1_3_2`, and one left on `(3, 1)` in `grid1` is on `grid0_3_1` rather than the `grid0_3_2` that grid was last
left on. A and R2 also fall to `grid1_3_1` under the old per-grid code, so they falsify it on their own.

**Leaving the campaign.** In boot 1 the cursor was left on `grid0_3_2`, backed out through `Grid Selection` to `Main
Menu`, and `RACE CAMPAIGN` re-entered: `Cell Selection` opened on `grid0_3_2`, same screen object. Boot 2's R2 row does
the same across a leave and lands on the carried slot. The screen object outlives the campaign, so the slot does too;
`CampaignStage` was rebuilt on every `RACE CAMPAIGN` and forgot it.

**What the slot is checked against: the new grid's cell must show no lock glyph.** The decompile's filter is
`FUN_088a37cc(selector, 4, x, y, 4) == 0`, a flag test on the lock layer (layer `4`) of the tile at the slot, so the
question is the glyph, not the `Locked` byte (the default scan reads the byte; the two differ on any cell a medal
unlocked). Rows B2 to E1 were taken on a fresh profile, where byte and glyph agree on every cell and so cannot tell
them apart; G1/G2 were taken after the two races had put a gold on `grid0_3_2` (the saved medal persisted across a
reboot), which hides the glyph on its six hex neighbours without touching their `Locked` byte:

| # | Walk | Read | Reading |
| --- | --- | --- | --- |
| B2 | cursor left on locked `grid0_2_2`; enter `grid1` (has a locked `grid1_2_2`) | `grid1_3_1` (default) | glyph at the slot: rejected |
| B3 | cursor left on locked `grid1_2_2`; enter `grid0` (has a locked `grid0_2_2`) | `grid0_3_1` (default) | same |
| C1 | cursor left on locked `grid0_2_2`; leave and re-enter **the same grid** | `grid0_3_1` (default) | not carried even within one grid |
| D2 | `grid0_2_2`'s `Locked` byte written 0 (`cell + 0xb9`, was 1) while on `Grid Selection`; cursor left on it; re-enter `grid0` | `grid0_2_2` | glyph gone, carried (byte and glyph agree) |
| E1 | cursor left on `grid0_2_2` (byte now 0); enter `grid1` where `(2, 2)` is locked | `grid1_3_1` (default) | the **new** grid's tile decides, not the old one's |
| **G1** | gold on `grid0_3_2`; cursor left on `grid0_2_2` (byte `+0xb9` read **1**, glyph hidden by the gold neighbour); leave and re-enter `grid0` | `grid0_2_2` | **the glyph decides: the raw byte rule would have reset it** |
| G2 | same boot; cursor left on `grid0_2_1` (byte absent, glyph still drawn, no medal beside it); leave and re-enter | `grid0_3_1` (default) | control: a visible glyph resets it |

G1/G2 are one boot each, one walk each (frames `71`-`74` under a scratch directory, not kept). The first
implementation keyed on `Locked == false` and would have failed G1; it now asks the screen's own lock predicate
(`CellSelection::selected_is_locked`: byte set, no medal of its own, no medalled hex neighbour).

**Not measured:** a slot the new grid has no cell at (every slot tried existed), a glyph still fading out at the
moment of re-entry (the lock layer's fade flag is a second bit this walk did not separate), anything on HD/Fury, and a
grid reached by the game's own unlock path rather than the `Locked` poke.

**Implemented** (`crates/game/src/app/campaign_stage.rs`, `CellCursor`, four unit tests): the slot is the cell's
`(x, y)` from its name (`Cell::grid_coords`); `restore` selects the cell at the slot and puts the cursor back on the
default if `selected_is_locked()` says that cell still shows a glyph; the records store carries it across
`RACE CAMPAIGN` openings and relaunches (see "Where the campaign reopens" below; written when the campaign closes on any path, including launching a race). HD/Fury run the
same code through the shared stage: **chosen, not measured** there. Confidence **90** for the shared slot and its
persistence across leaving the campaign (decompile plus a runtime read on two boots, one binary), **85** for the
glyph filter (a runtime read, G1 and its control seen once each, the decompile's layer-4 flag test agreeing).

### Where the campaign reopens: kept across launches, ours (2026-10-29, `campaign-cursor-memory`)

**Measured, original (PPSSPP, `pulse-psp-usa`, "Where the cursor lives" above):** `Cell Selection`'s cursor is one `(x, y)`
slot shared by every grid, and it survives backing out to `Main Menu` and re-entering `RACE CAMPAIGN` (the screen object
outlives the campaign).

#### The original's rules, read off the running game (2026-11-24, `campaign-cursor-memory`)

PPSSPP v1.20.4 (SDL, software renderer, muted), `pulse-psp-usa.chd`, a private copy of the memory stick, four boots (two reboots between them). The
cursor is read as raw state, not only from a frame: a breakpoint at `CellSelection_Update` (`0x088d6430`, screen object
`a0` = `0x08d73170` on every read, the selected cell pointer at `+0xdc`, its name through `cell+0x74`) and at
`GridSelection_Update` (`0x088dec24`, screen object `0x08d357e0`), each frame read alongside.

**Falsifiers, written before the first capture.** Two earlier readings could not decide because the carried value was
also the default. Every walk here launches from a slot that is not the grid's first-unlocked default (`3_1`) and shows no
lock glyph, so "persists" and "resets" predict different cells.

| Question | Walk | Read | Falsifies |
| --- | --- | --- | --- |
| (a) a race and back, QUIT RACE | `grid0_3_2` (Time Trial), launch, pause, QUIT RACE | `Cell Selection` on `grid0_3_2`, same screen object | "resets" (default `3_1`) |
| (a) the same, another mode | `grid0_2_3` (Single Race, Metropia White), QUIT RACE | `grid0_2_3`, same object | "resets", and "Time Trial only" |
| (a) a finished race | `grid0_3_2`, then `grid1_3_2`, then `grid1_3_2` again, each finished and walked through `EndRace Results`, `Rewards`, `Race End Save`, `Menu`, `Kill Game` | `Cell Selection` on the raced cell each time (gold medal drawn), same object | "resets" |
| (b) leaving to `Main Menu` | slot `3_2` on `grid0`, back out to `Main Menu`, `RACE CAMPAIGN`, enter `grid1` | `grid1_3_2` (boot 2; the 2026-10-02 rows A and R2 are the same walk on a fresh profile) | "default" (`grid1_3_1`) |
| Grid Selection, leaving | tile `Grid 6` (page 2 of 4), back to `Main Menu`, `RACE CAMPAIGN` | opens on **page 2 with Grid 6 highlighted**, twice (boots 1 and 2); screen object unchanged | "resets to Grid 1 page 1" |
| (c) a reboot | cursor on `grid1_3_2`, Grid Selection on `Grid 2`, a profile write after the last move (`PROFILE.BIN` mtime advanced at the finish of each last race, 02:04:35 and 02:09:25), PPSSPP stopped by pid, restarted | Grid Selection on `Grid 1`, `Cell Selection` on `grid0_3_1` (the default), both boots; the gold on `3_2` and `grid1_3_2` persisted, the cursor did not | "persists" |

**Result.** (a) The cursor survives a race and back, QUIT RACE and a finished race alike, in the two modes tried.
(b) Re-confirmed. Grid Selection's grid and page survive leaving the campaign. (c) **Neither the cell slot nor the grid
survives a reboot**: the game does write the profile after the cursor sat on a non-default cell, and the next boot
opens on `Grid 1` / `grid0_3_1`. `PROFILE.BIN` differs in 78,900 of its 79,243 bytes between two writes (it is rewritten
scrambled), so the bytes cannot be diffed for a slot field; the reboot read is the test.

The grid screen's fields, from the same reads: `+0xdc` the selected grid index (0..15, `Grid 6` is 5), `+0xe0` the page
(0..3; `Grid 6` is page 1), `+0x114` a tile counter that reads 0 right after a re-entry while the highlight is on the kept
grid, so it is not the highlight. The 2026-10-29 decompile's reading of `+0xdc` as a sentinel written `-1` on every
entry does not match the live value (5 on re-entry), and `+0xe0` does survive a leave. A grid entered by `confirm` is the
grid the cursor reopens on after the race (`Grid 2` after racing `grid1`, read in `+0xdc`).

**Not reproduced.** The 2026-10-08 reading, a QUIT RACE from a Head2Head cell (`grid4_5_2`) that landed on the grid's
default cell, was not repeated: that grid needs far more progress than the profile had, and its launch cell was not
recorded, so a mode dependence (Head2Head only) is not excluded. Speed Lap, Zone and Tournament cells were not walked.

**Method caveats.** The finished races armed the original's Autopilot pickup and wrote `g_race_laps` to 1
(`scripts/psp-postrace.py`'s arming) to reach `EndRace` quickly: this is a path test, not a physics measurement. `grid1`
was opened by writing its `PI_Grid` `Locked` byte (`0x08f609e0 + 0xa0`, the 2026-10-02 poke) before the first walk; after
the reboot its byte read 1 again and `grid1` still opened, so the test the screen applies is not that byte alone (not traced). Confidence **85** for (a), (b) and the Grid Selection grid
and page (RAM and frame agree, repeated), **80** for (c) (two reboots, the write confirmed by mtime, one profile and
one binary), **60** for the field meanings above, **40** for Head2Head.

**Ours versus the original.** Ours already matches (a), (b) and the Grid Selection rule. It differs on (c) alone:
`[[campaign_cursor]]` keeps the cell and the grid across a relaunch. That is a request (below) and our product
rule (progress persists with no save slots), so it stays: the trade-off is that a player who wants the original's fresh
`Grid 1` on boot gets the grid they left instead. It throws no player state away, which a reset would.

**Ours, not the original's** (request, 2026-10-29: store the selected grid and cell in campaigns, so
navigating through it returns quickly to where the player left off): the same slot **and** the grid `Grid Selection` was last
on persist per campaign in `records.toml`, so the rule holds after a relaunch too.

- One `[[campaign_cursor]]` row per campaign (`oag_records::CampaignCursorRecord`), filed under
  `records::campaign_title` (a pressing's own campaign) or a mod campaign's `records_title`, so custom campaigns
  (ADR-0077) each keep their own. The grid is stored **by name** and the cell as the slot `(x, y)`: a mod campaign that
  dropped or moved the grid misses the lookup (`CellCursor::grid_in`) and the screen opens on its default; a slot the
  grid has no unlocked cell at falls to the first-unlocked default (`CellCursor::restore`, the measured rule).
- Entering `Grid Selection` lands on the kept grid (Pulse, Omega, 2048: the page of that tier; HD/Fury: `Campaign
  Selection` opens on the campaign that grid belongs to and its `Grid Selection` on the grid). Opening a grid lands
  on the shared slot, which is that grid's last cell when it is the grid last left. **Not per-grid memory**: that was
  falsified against the original (rows A, B1) and the original's rule is kept where it was measured.
- **A campaign of one grid skips `Grid Selection`** (request, 2026-11-09): picking it opens that grid's `Cell
  Selection` and `Back` there closes the campaign to the picker it came from (`CampaignStage::skips_grid_selection`:
  one grid, no `Campaign Selection`, not the editor). It applies on every title and every source (mod campaigns, the
  editor's saves; HD/Omega mods draw the HD screens with no chooser, so the same rule). A disc campaign never has one
  grid (Pulse 16; HD/Fury 8 each behind `Campaign Selection`). The cursor memory needs nothing: the grid slot is
  still filed on entry (`open_cell_selection`) but a one-grid campaign has no `Grid Selection` to land on it.
  Tests: `campaign_cursor_ground_truth::a_one_grid_campaign_opens_on_its_cells_and_back_returns_to_the_picker`
  (Pulse; also asserts the 16-grid campaign still opens `Grid Selection`) and
  `campaign_stage::tests::only_a_lone_grid_without_a_chooser_skips_grid_selection` (the decision, any title).
- Written when the campaign closes or launches a race (`session/campaign.rs`, `keep_cursor`) and when the process
  ends with a campaign screen open (`Session::keep_campaign_position`), never per move.
  **Off the render thread**: `records::save_in_background` clones the store and writes it on an `oag_thread::Task`
  (newest copy wins; `finish_background_saves` joins it at exit and at the end of a `--drive` run). Every save the
  session makes goes through it now: the cursor, the difficulty, race results (`frame.rs`, `escape.rs`) and loyalty
  (`endrace.rs`). One `WRITING` lock serialises every write of the file and an inline `records::save` (tests,
  tools) supersedes a copy still waiting; `records::load` returns the newest copy handed to the background writer (no disk wait), so a read
  right after a save sees it. Order: `records::tests::background_saves_land_in_order_and_none_is_lost`; the
  results save landing beside the cursor: `campaign_cursor_ground_truth::the_cell_raced_is_the_one_the_campaign_reopens_on`.
- Back from a race: `RETURN TO GRID` selects the cell raced (`reopen_cell_selection`, HD's measured-by-choice keep).
  Pulse's pause-menu QUIT RACE and a finished race both land on the cell raced (measured 2026-11-24, "The original's
  rules, read off the running game"; the one earlier reading to the grid's default cell, Head2Head `grid4_5_2`,
  2026-10-08, was not reproduced). Launching a cell files the shared slot and `open_cell_selection` restores it, so ours
  lands on the cell raced too (`campaign_cursor_ground_truth::the_cell_raced_is_the_one_the_campaign_reopens_on`, a real
  launch then `escape`). **Matches the original** on the two modes walked.
- Per title: **Pulse (PSP, PS2 inherits), HD/Fury, Omega, 2048** share `CampaignStage`, so all four are wired.
  Pointer/touch: remembering sets the same model selection a hover does; a click on the remembered
  hexagon confirms, a click elsewhere moves (`campaign_pointer_ground_truth::pulse_a_remembered_cell_answers_a_click_like_a_picked_one`).
- **Pure** (no `CampaignStage`; `pure_chain`): **keeps no position**, as the original does not (walked 2026-12-03,
  [pure-campaign.md](../formats/pure-campaign.md#the-cursor)): `SINGLE PLAYER` opens the mode screen on its first row in
  every run, every chain screen arrives on its first row, and a quit or finished race lands on `Main Menu`
  (`campaign_cursor_ground_truth::pure_chain`). Nothing is filed in `[[campaign_cursor]]`, and a row an earlier build
  filed is not read. The team is kept, as on every title.
- **2048** (the touch event map, no `CampaignStage`): `follow_launch` files the event started (`Launch::Event`, and a
  downloadable campaign's `Launch::Cell`) in the same row, and `finish_loading` puts the map's cursor on it
  (`Frontend::select_campaign_event`) after the progress is folded in; a name the map no longer lists leaves the
  default (Event 1). A race off the map returns to it the same way
  ([endrace-2048.md](endrace-2048.md#back-to-the-campaign-map)), and so does the next launch. Test: `campaign_cursor_ground_truth::the_2048_map_reopens_on_the_event_last_started` (extracted Vita
  PCSF00007, a seeded Event 1 bronze so Event 2 is open; `--drive` reports the map's cursor as `map_event`).
  Pad and pointer land the same: the cursor is the map's own `selected`, which a tap sets too.
  **Lineage, 2048 against Omega: checked, differs**: Omega's campaign is HD's `CampaignStage` (already remembers
  per campaign, ported above); it has no touch event map, so there is nothing to wire there.
- Compare shots: `--menu-page grid-select`/`cell-select` never read the store; PNGs byte-identical before/after, also
  with a populated profile.
- Tests: `crates/game/tests/campaign_cursor_ground_truth.rs` (real `--drive` sessions, two launches on one profile),
  `records::tests::the_campaign_cursor_is_kept_per_campaign_and_round_trips`, `campaign_stage::tests::the_kept_grid_is_found_by_name_and_a_missing_one_is_the_default`.
  `--drive` reports a campaign screen as `screen=campaign`, `screen.id=selection|grid|cell`, `focus=<grid or cell name>` (on `selection`: the `campaignList` entry id, `FE_RC_FURY`, `FE_RC_HD`, `FE_RC`, and its index in the list; before 2026-11-05 `Fury`/`Hd` and 1/0),
  Pure's chain as `screen=pure-chain`, `screen.id=<step>`, `focus=<row>`.
- Omega: **ported**, walked through `--drive` on `data/extracted/ps4` (slot `(3, 2)` filed under `wipeout: omega
  collection`, a relaunch reopens `Grid Selection`); HD: walked too (`grid9` kept, a relaunch lands on it; the grid kept
  reaches `Campaign Selection` through `CampaignSelection::at`).

## Open

- ~~`Cell Selection`'s initial cursor was "first cell in document order"~~ -
  **wrong, found and fixed, `pulse-campaign` lane, 2026-09-28.** A live
  PPSSPP capture (fresh profile) opens `grid0`'s own `Cell Selection` on
  `grid0_3_1`, never `grid0_2_1` (`grid_00.xml`'s own first-listed cell,
  what `CellSelection::new`'s old `index: 0` picked). `CellSelection_OnEnter`
  (`0x088d59c4`), decompiled in full this pass, scans document order for the
  first cell whose own `Locked` byte parses as the literal `false` - an
  absent attribute or an explicit `true` are both skipped, which lands on
  `grid0_3_1` (fourth listed, first explicit `false`) exactly. See
  `docs/ghidra/functions/psp-pulse-usa/race-campaign.md`'s new
  "`CellSelection_OnEnter`'s own default-cursor scan" section for the full
  decompile, and `crates/ui-screens/src/campaign.rs`'s `CellSelection::new`. **Still
  open**: the cursor is separately confirmed to *persist* across a back-out
  to `Grid Selection` and a re-entry in the original, live-tested twice this
  pass - this build's own `CampaignStage::open_cell_selection`
  (`crates/game/src/app/campaign_stage.rs`) rebuilds a fresh
  `CellSelection` on every call instead, so a re-entry here always lands
  back on the document-order default rather than wherever the player left
  it. ~~Not fixed this pass.~~ **Fixed, 2026-09-28 (`pulse-campaign-flow`
  lane)**: `CampaignStage` now keeps a per-grid `CellCursors` memory (**superseded
  2026-10-02**: the cursor is one slot shared by every grid and kept across leaving the
  campaign, see "Where the cursor lives" above),
  written by `back_to_grid_selection` and restored by
  `open_cell_selection` (test
  `campaign_stage::tests::a_re_entered_grid_restores_the_cursor_it_was_left_on`),
  and verified live under Xvfb: moved to `grid0_3_2` (Time Trial, Metropia
  White), backed out to `Grid 1`, re-entered on `grid0_3_2`. ~~**Chosen, not
  measured**: that the memory is keyed per grid (a grid never entered keeps
  its own first-visit default) and that it is forgotten once the campaign
  screens close~~ - **both falsified 2026-10-02 (`pulse-cursor-live`)**: one slot is shared
  by every grid and survives leaving the campaign, see "Where the cursor lives" above.
  Still chosen, not measured: HD/Fury share
  `CampaignStage`, so their `Cell Selection` now persists the cursor too,
  though only Pulse PSP was observed doing it. **Decompile, 2026-10-02
  (`pulse-loyaltybar`, 70; measured and implemented the same day, above)**: the original keeps the cursor as the `Selector` widget's own
  `(x, y)` slot, shared by every grid, so the per-grid keying above probably disagrees on a
  second grid (it would keep `(3, 2)` if the new grid has a cell there). Not changed: see
  [`race-campaign.md`'s section](../ghidra/functions/psp-pulse-usa/race-campaign.md#where-cell-selection-keeps-its-cursor-across-a-back-out-2026-10-02-pulse-loyaltybar)
  for the law and the live check that would settle it.
- ~~The scrolling tip ticker and the button-legend footer row are still not
  drawn.~~ **Both draw, 2026-09-21** - see "The tip ticker, the Confirm/Back
  legend, `Cell Help` and a podium" above. The scroll speed itself is still
  unmeasured against a live PPSSPP frame.
- **`--menu-page grid-select`'s own capture re-checked against
  `grid-selection-page1-grid0-unlocked.png`, 2026-09-25: the earlier "no new
  gap" pass under-checked this.** A side-by-side crop comparison (not just a
  text-content read) found five real render differences, closed here off
  the disc's own data unless noted:
  - **`Medals`/`Required` formatted backwards.** `GridSelection_Update`
    (`0x088dec24`) binds `Medals` through `FUN_08972550(..., s__d__d_08a83544, ...)`
    - the literal at `0x08a83544` reads `"%d/%d"`, unpadded - and `Required`
      through the literal at `0x08a83568`, which reads `"%03d"`, not the `"%d"`
      `race-campaign.md`'s own table previously read it as (corrected there
      too, this change). This build had it backwards: `Medals` was
      zero-padded (`"04/08"`) and `Required` was not (`"12"`); the disc shows
      `"0/8"` and `"012"`. Fixed, `oag_ui_screens::campaign::draw::grid_draw_list`.
  - **The selected hex/cell drew plain white, not tinted.** A shared,
    non-PI001 widget routine (`FUN_088a5700`, reached off the `Selector`/
    `SelectorGlow` widget-name strings at `0x08a7f130`/`0x08a7f178`) pulses
    the selected tile's own colour on a continuous ~1s cycle between
    `0xff33a6b9` and white - `CellMode_Definition.xml` itself only authors
    `Selector` at a fixed, multiply-neutral `i="0xffffffff"`, so this build's
    plain white was the XML's own default with no runtime tint applied at
    all. Fixed as a static draw of the cyan endpoint (`SELECTOR_TINT`,
    `oag_ui_screens::campaign::draw`) - the real widget animates and this build's
    draw-list builder has no clock to animate it with, so this always shows
    the phase `grid-selection-page1-grid0-unlocked.png`/
    `cell-selection-grid0-default-cell.png` happen to have caught, not the
    full pulse. Applied to both `grid_draw_list` and `cell_draw_list`, since
    `race-campaign.md` already documents this widget family as shared
    between the two screens, not `GridSelection`-only.
  - **`Grid Selection`'s locked/unlocked tier hexes drew plain white, not
    dimmed.** `GridSelection_PopulateTiles` (`0x088de6f4`) tints every tier's
    own base hex - locked or not, unconditionally - to RGB `0x34acc2` at
    roughly half alpha; only the lock glyph itself (white, full alpha, the
    same as this build's own untinted default) distinguishes locked from
    unlocked. Fixed (`TIER_OUTLINE_TINT`), `grid_draw_list` only - **not**
    `cell_draw_list`: `CellSelection_PopulateGrid` never calls
    `GridController_SetTileColor` on the base-hex layer at all, so `Cell
    Selection`'s own hex outlines stay at the XML's own default there, a
    real asymmetry between the two screens rather than an oversight. `Cell
    Selection`'s own `Outline_x_y` widgets *do* author a colour
    (`i="FEGlobals->CM_HEX_Outline"`) - **already resolved, not an open
    question**: see the `pulse-campaign` lane's 2026-09-28 correction below,
    this bullet's own "not one of the two confirmed names" claim was stale
    the day it was written.
  - **The up/down page arrows never greyed out.** `FUN_088de9bc`, called at
    the end of every `GridSelection_Update`, tints `up arrow` to
    `0xff505050` when already on the first page and `down arrow` to the same
    grey on the last page, full white otherwise - `CellMode_Definition.xml`
    authors both at a fixed white, so again this was the untinted default.
    Fixed (`ARROW_DISABLED_TINT`), `grid_draw_list`.
  - **The detail panel's row labels/values read smaller, relative to the
    panel, than `grid-selection-page1-grid0-unlocked.png` shows.** Pixel
    measurement (cap height of `0/8`'s glyphs against `GRID 1`'s own, both
    against the same 960x544 frame): the reference's `default`-role text
    measures roughly 16px against the `Menu`-role title's 22px, a ~0.73
    ratio - closer to this build's own `small` role (17/22, `docs/ui/menus-original.md`)
    than to `default`'s own documented `13/22`. Neither `Medals`/`Points`/
    `Required`/their titles author an explicit `scale=` in
    `CellMode_Definition.xml` (checked directly, `just wad cat`), so if this
    is real it points at `FaceScales::default()`'s own `13/22` ratio being
    wrong rather than a per-widget fix - a shared constant several other
    screens also read, and not something this pass's one glyph-height
    measurement is rigorous enough to change safely. **Not fixed - left
    open, named here rather than guessed at.** The measurement method itself
    is crude (a single global brightness threshold, no font-metric baseline)
    and should be treated as a lead, not a confirmed number.

    **Confirmed real, `pulse-campaign` lane, 2026-09-28 - a direct
    same-widget comparison, not another single-screenshot cap-height ratio.**
    A first check against the `.fnt` files' own `+0x10` line-height field
    (`docs/formats/fnt.md`'s table, and a new one-off read of the raw
    glyph records:
    `pulse_text.fnt`'s own `'S'` glyph is 12px tall at line-height 13,
    `Pulse_20.fnt`'s is 19px at line-height 22) looked like it closed this as
    "two different bitmap fonts, cap-height ratios need not match line-height
    ratios" - but that reasoning doesn't survive comparing the *same* widget
    on the *same* capture instead of two different widgets on two different
    captures. `ours-cell-select-fresh.png`
    (this build, fresh profile, `--menu-page cell-select`) and
    `02-cell-selection-default-window.png` (a fresh live PPSSPP capture this
    pass took, `pulse-psp-usa.chd`, both 960x544) crop identically at
    `(538,165)-(700,190)` for `"Speed class"`'s own row: the reference reads
    **18px** tall (cyan-threshold scan, first to last non-black row) against
    this build's **11px**, a 64% difference visible by eye in the crop, not
    just in the numbers - not a brightness-threshold artifact, since both
    crops are read with the identical script against the identical widget.
    `crates/ui-screens/src/campaign/draw.rs`'s `text_draw` draws every `font="..."`
    role off the **Menu** face's own glyphs, scaled down by
    `layout.face_scale(&text.font)` (`13.0/22.0` for `"default"`) rather than
    loading a separate small atlas - a technique that only reproduces the
    original if that ratio is the one the original itself effectively draws
    at, and this comparison says it is not, for this text specifically.
    **Fixed, same pass, once the actual draw path was read rather than
    guessed at - `FaceScales::default()` itself was never the bug.**
    `TitleScale` is confirmed `1.0` on the PSP (`Skin.xml`'s own `<Variable
    global="TitleScale">`, ruling out a title-side scale confound), which
    left `crates/ui-screens/src/campaign/draw.rs`'s own `text_draw` as the only
    other place the ratio could be applied wrong. It was: `text_draw`
    already routes a `font="default"` widget through
    `oag_ui_screens::campaign::footer::face_role`, which since the `face_atlas_slot`
    fix (2026-09-21) resolves to `Draw::FacedText { role: "Default", .. }` -
    a real second atlas (`pulse_text.fnt`, loaded at its own native size),
    not the `Menu` atlas faked smaller. `crates/ui/src/quads/text.rs`'s
    `push_text` confirms the atlas is read at face value: `(cell.width as
    f32 * scale, cell.height as f32 * scale)` off whichever atlas `slot`
    names, so `scale = 1.0` on `GlyphSlot::Face` already draws the `Default`
    atlas's own 13px-line-height glyphs at their native size. `text_draw`
    was still multiplying that `scale` by `layout.face_scale("default")`
    (`13/22`) on top - shrinking already-native-sized glyphs by another
    `13/22`, roughly 60% too small, which is exactly the ~64% gap this
    pass's crop measurement found. **The identical bug, already found and
    fixed one widget over**: `oag_ui_screens::campaign::footer`'s own `face_scale`
    (`crates/ui-screens/src/campaign/footer.rs:97`) carries the correct form -
    `"default" => 1.0` with a doc comment naming this exact shape - for the
    footer's `Confirm`/`Back`/`Help` prompts, landed when `face_atlas_slot`
    did; `Layout::face_scale` (`crates/ui-screens/src/campaign.rs`, feeding every
    `Line1`..`8`/`Title`/`Track Line`/`Speed class` label on both screens)
    was simply never given the matching fix. Now is: `"default" => 1.0`,
    mirroring `footer::face_scale` exactly. `"small"` is untouched - no real
    `Small`-role atlas is ever loaded, so that text still has to fake its
    size out of the `Menu` atlas's own glyphs, the ratio it always needed.
    Verified against the same aligned crop: this build's `"Speed class"` row
    now reads within a pixel of the PPSSPP reference's 18px at the same
    960x544 scale, both screens' full panels visually match side by side,
    and `cargo nextest run -p oag-ui campaign`/`-p oag-game campaign` both
    stay green - nothing asserted the old, wrong size. Confidence 92.
  - **The title bar text (`RACE CAMPAIGN`) was flagged as possibly
    oversized** - checked against the open question (tracked in this
    project's own frontend handover) of whether Pulse's chrome title should
    flip from the row face to its own taller `Title` role. A scale-normalized crop (both
    frames resampled to the same 960x544) shows the two titles close to the
    same size by eye, and a rough cap-height measurement reads *larger* in
    the reference (36px) than in this build (32px) - the opposite direction
    from "ours is too big." Given the noise in that measurement (the title's
    own `pulse="true"` glow inflates a brightness-threshold height
    differently between the two images) and that it does not support a
    same-direction fix, this capture is read as **not settling** the
    row-face-vs-`Title`-role question either way; the `Next Steps` in that
    handover file stand unchanged.

  The reference frame's scrolling tip and `AAA` badge still draw as an empty
  bar in ours - **not a new finding**,
  `oag_ui_screens::campaign::draw::grid_draw_list`'s own doc already names this as
  `--menu-page`'s own known gap (the capture has no `CampaignStage` behind it
  to drive the ticker's clock or its tip list), not a live-game defect. The
  two captures otherwise disagree only on medal/points state (this
  worktree's own `records.toml` carries real progress, `04/08` gold rather
  than the reference's fresh-profile `0/8`) - a data difference, not a
  rendering one.
  - **`Cell Selection` against `cell-selection-grid0-default-cell.png`,
    checked the same way, time allowing:** the same selected-hex cyan glow
    (now fixed, see above) and the same dim locked-cell outlines/white
    padlocks as `Grid Selection`'s own (the `Outline_` tint the previous
    sentence's own parenthetical named as `Cell Selection`'s one open item
    turned out already fixed - see the `pulse-campaign` lane's 2026-09-28
    correction above). Text formatting, row layout and the
    detail panel's own scale were not separately re-checked against this
    frame this pass - the two screens share `text_draw`/`FaceScales`, so the
    panel-scale bug confirmed above (the `pulse-campaign` lane's 2026-09-28
    direct comparison) applies here too, unverified against this specific
    frame but the same code path.
- **A previous pass's live-walk cell (`grid0_2_1`) is now locked under this
  pass's own rule** - it authors no `Locked` attribute, which defaults to
  `true`, and has no medal or medalled neighbour on a fresh profile. The
  "launch path... driven live" bullet below recorded a walk through that
  exact cell; repeating it today would refuse `Confirm` rather than reach
  `Team Selection`. `grid0_3_1`/`grid0_3_2` (both author `Locked="false"`) are
  the cells to re-walk with, or any cell after the profile has earned it or
  a hex-adjacent medal.
- ~~PPSSPP was not captured against this pass.~~ **Captured, `pulse-campaign`
  lane, 2026-09-28** - the first live PPSSPP capture of this leg.
  `scripts/psp-frontend-capture.py` now walks it (commit `996fb2ab`), and
  this pass drove it by hand under Xvfb `:93`/port 45001 for the
  aligned-crop comparisons the fixes above cite. **The walk is one hop
  shorter than assumed: `Main Menu` (`FE_RACE_CAM`) confirms straight into
  `Grid Selection`, with no `TournamentLoad` frame ever observed** - a 50ms
  poll right on the confirm press, on a genuinely fresh profile (all four
  first-boot dialogs answered first), never caught one. `MainMenu_Definition.xml`
  explains why without contradicting `TournamentLoad`'s own authored
  `Dialog`/`Redirect` blocks (`Icon="Warning" TextID="MSC_MSG_AUTOSAVE3"
  NumOptions="0"`, gated `Entry item="DialogMenu" equals="MSC_SQ_MSG7" goto="Grid
  Selection"`): a zero-option dialog has nothing for a player to answer, so
  it can resolve to its own redirect in fewer ticks than this project's
  polling cadence catches - a `Redirect` passing through in zero rendered
  frames, not evidence the screen or its dialog are unauthored or skipped.
  Say "no frame observed on either a fresh or a returning profile", not
  "never appears" - this pass could not tell those apart. The `Grid`/`Grid1`
  crossfade-vs-settled-state question and the empty-hex-fill-on-a-fresh-save
  question are **still open**; this pass's own profile stayed at zero
  medals throughout (see the cells re-walked below), so neither was
  reachable from it either.
- ~~`Cell Help`'s own overlay is read but not drawn.~~ **Draws as a static
  panel, 2026-09-21** - see "The tip ticker..." above. Its `Viewport`/
  `Animation` scroll timeline (`LimitVerticalScroll="10"`) is still not
  scripted, on purpose.
- ~~The Selector cursor's exact centering is unmeasured.~~ **Fixed
  2026-09-14.** `hex_filled.mip`/`hex_outline.mip` decode to a 32x32 4bpp
  indexed image (`Data.wad` on `pulse-psp-eu.chd`, measured directly off the
  blob's own header and palette alpha), so the selected hex is always 32x32
  against `Selector`'s own authored 42x43
  (`pulse_assets.mip`, `l="42" m="43"`) - `CellMode_Definition.xml` authors
  no offset between the two on either screen, only `Selector`'s own default
  `x="30" y="95"`, which `hex_rect` already overrode outright. Top-left
  aligning a 42x43 sprite to a 32x32 hex's own corner (what this build did
  before) draws the cursor visibly down-and-right of the hex rather than
  around it - confirmed live, `xdotool` hovering a tier on
  `pulse-psp-eu.chd` at 2026-09-14's window scale, screenshot on file with
  the `campaign-pointer` lane. `oag_ui_screens::campaign::centred_selector_draw`
  centres the two rects on each other instead - **chosen, not measured**:
  both sprite sizes are the disc's own, but nothing on disc says centring is
  the right rule for the gap between them, only that top-left alignment
  reads wrong. `the_selector_is_centred_on_the_selected_hex_not_top_left_aligned`/
  `cell_selections_selector_is_also_centred_on_the_selected_hex`
  (`crates/ui-screens/src/campaign/tests.rs`) pin the two screens' own resolved
  rects.
- ~~The launch path is wired but not interactively played in this pass.~~
  **Driven live, 2026-09-14**, mouse-only, under Xvfb with `xdotool`
  (`docs/architecture/menus.md`'s recipe): `RACE CAMPAIGN` -> hover/click a
  tier -> hover/click a `Race` cell (`grid0_2_1`, `16_Track`) -> `Team
  Selection` -> click the ship -> `--autopilot` to the results table -> back
  on `Cell Selection`, `Line6`/`Line7` still read `"0/3"`/`NICHT VERFÜGBAR`
  (German for "none") because both runs (default skill, then
  `--autopilot-skill ace`) finished 4th of eight - this build's default
  `settings.toml` already races opponents at `ace`, the ceiling the flag
  also names, so there was no headroom left to podium without editing a
  config outside this worktree, which this pass declined to do. ~~Still
  open: a live capture of `Line6`/`Line7` actually reading a nonzero
  medal.~~ **Closed, 2026-09-21** - see "The tip ticker..." above: a
  worktree-local `[ai] difficulty = "novice"` (never committed) plus
  `--autopilot-skill ace` finished `grid0_3_1` 1st of 8, and `Cell
  Selection` read `Points 3/3` / `Best Gold` back.

### Wipeout HD/Fury, 2026-09-21: measured on RPCS3

**The real disc has a `Campaign Selection` screen ahead of `Grid Selection`
that this build does not model at all, and its default reaches `Fury`
(`grid8`..`grid15`), not the base campaign `grid0`..`grid7` lives in.**
`scripts/rpcs3-drive.py`'s own `RACE_WALK` already named the shape
(`"Campaign Selection", "Grid Selection Fury", "Cell Selection", ...`) but
this is the first pass to boot it and notice what it implies. Confirmed
twice, on separate boots (own `--config` copy under
`rpcs3-scratch-config.yml`, Xvfb :77, `just
rpcs3-preflight` OK beforehand):

1. Pressing `cross` with no d-pad input at every screen (every other step's
   own default-highlighted row, matching `RACE_WALK`'s own doc comment)
   lands on `Fury`'s `grid8` (`"blitzed"`, `Eliminator`, `The Amphiseum`),
   confirmed by the `EVENT 01/08` counter (`grid_08` is the first of
   `DATA00`'s eight Fury-only grids) and the screen title reading
   `CAMPAIGN` over a red skin, not the grey one this build's own capture
   uses.
2. Adding one `down` press at `Campaign Selection` before confirming landed
   on the exact same `grid8` cell again - `down` is not the toggle between
   the two campaigns, or there is no toggle reachable this way at all.

~~This build's own `oag_hd`/`oag_ui_screens::campaign` has no `Campaign Selection`
state whatsoever~~ - **Modelled and driven, 2026-09-21**, see
"Wipeout HD/Fury: `Campaign Selection`, 2026-09-21" above:
`oag_ui_screens::campaign::selection` reads the screen off `DATA06`'s own copy of
`CellMode_Definition.xml` (the precedence-resolved `DATA02` copy this
build otherwise reads has no such screen at all), `right` on the pad is
measured, three separate RPCS3 boots, as the toggle to the base `Wipeout
HD` campaign, and `crate::campaign_stage::CampaignStage` now opens on it
for HD, slicing the sixteen grids into `grid0`..`grid7`/`grid8`..`grid15`
per the confirmed entry. Screenshots:
`01-down.png` (`grid8`, `NOVICE`
rung), `02-triangle.png` (`SKILLED` rung, same cell) - this session's own
worktree, not committed (game content). Confidence 85 on "the screen exists
and defaults to Fury" (two independent boots, consistent); confidence 85 on
`right` reaching the base campaign and confidence ~50 on `up`/`l1`/`r1`
being no-ops rather than a redundant second toggle - see the new section's
own "The toggle" subsection for the three-boot breakdown.

**A second, unplanned finding directly relevant to priority 4's own
question** (which target triple `Elimination`/`NitroBattle` reads):
`Fury`'s `Eliminator` cell's difficulty rungs are named **`NOVICE`**/
**`SKILLED`** on screen (`TARGET 200 (NOVICE)` -> `TARGET 200 (SKILLED)`
after a difficulty press, same numeric target, different rung name), not
`Gold`/`Silver`/`Bronze` - first-party UI evidence, not a decompile, that
`Elimination`-family cells read a differently-named rung triple. This
corroborates, without proving the internal representation, the
`NitroElimNovice`/`Skilled`/`Elite` hypothesis
`crates/hd/src/campaign.rs`'s medal-law question opened with. The footer's
own legend icon reads as PlayStation `Square`
(`DIFFICULTY (NOVICE)`/`DIFFICULTY (SKILLED)`, confirmed by cropping and
zooming the frame), but empirically only a synthetic `triangle` press
changed the rung across a `square`/`triangle`/`l1`/`r1` sequence -
`square`/`l1`/`r1` were all no-ops. **Chosen not to chase which physical
button this actually is** (may be this rig's own `oag` RPCS3 input profile
disagreeing with the icon, or a dropped `square` press - see
`RACE_WALK`'s own doc comment on dropped presses at ~9 fps); the rung
**naming** is the trustworthy part of this finding, not the button.
Confidence 90 on the reading itself - two consecutive, distinct frames on
the real disc, the difference legible in both the `TARGET` line and the
footer legend, not a guess. Confidence unmeasured (0) on how far it
generalises: only one cell, one mode (`Eliminator`), was checked, so
whether every `Elimination`/`NitroBattle` cell reads this same
`Novice`/`Skilled`/`Elite` triple - as opposed to, say, a per-cell mix - is
not settled by this alone.

**2026-09-21, this hypothesis moved from RPCS3 corroboration to a direct
Ghidra reading.** `EBOOT-ps3-hdfury-eu.elf`'s own `PI_Cell` attribute table
(`0x008ae898`) lists `NitroElimElite`/`Skilled`/`Novice` as three of `PI_Cell`'s
own fields, immediately after `EasyGold`..`EasyBronze` - not a coincidental
string reuse. A separate save-migration string (`0x00779a98`) reads `"...to
have HARD(ELITE) for best skill level"`, independently measuring
`Novice`/`Skilled`/`Elite` as this title's own words for `Easy`/`Medium`/
`Hard`, matching this capture's own `TARGET 200 (NOVICE)` -> `(SKILLED)`
reading rather than merely being consistent with it. **Still not settled**:
which function actually compares a race result against this triple, and
whether it is one pass/fail number per rung or a three-tier medal ladder like
`Gold`/`Silver`/`Bronze` - see
`docs/ghidra/functions/ps3-hdfury-eu/race-campaign.md` for the full evidence
and its own "what is not determined" section.

- **Which archive copy of `grid_00.xml`..`grid_07.xml` the real screen
  shows by default is still not RPCS3-verified** - both attempts this pass
  landed on `Fury` instead of the base campaign; see above. This pass found
  offline (not RPCS3-confirmed) that the precedence-resolved flat copy's
  own numbers equal the per-difficulty copies' `hard` rung, not `medium`,
  corroborated on a *second* cell this pass (`grid0_3_2`: `DATA02` flat
  `3700`/`3800`/`4000` equals `DATA04`/`DATA06`'s own `hard` rung exactly)
  - see "Which archive copy... a real disagreement found" above. Whoever
  next finds a path to the base campaign from `Campaign Selection` can
  settle this in the same boot: `grid0_3_2` (`SpeedLap`, authors
  `Locked="false"` on the disc) discriminates the three rungs by 150-350
  units. `grid0_2_2`, this thread's earlier suggested cell, authors no
  `Locked` attribute at all - **this build's own rule** defaults that to
  locked on a fresh profile (itself chosen, not measured, per the unlock-
  reason bullet below), so it was not used here, but whether the real game
  gates it the same way is not itself established; neither cell has been
  reached on RPCS3 yet. `scripts/rpcs3-drive.py browse`, `just
  rpcs3-preflight`, `docs/formats/hd-frontend.md`'s "How this was
  measured".
- ~~The stray hex outline on `Cell Selection`~~ **Fixed 2026-09-21** - it
  was `Selector` centred on the wrong rect, not a seventh cell; see "The
  stray hex outline was `Selector`, not a seventh cell" above. Left open by
  that fix: whether `Medal_{x}_{y}`'s own oversized-atlas widget draws
  correctly sized once a real medal exists to show it (untestable on a
  fresh profile).
- ~~**The 3-D flyer model behind `Grid Selection`** is not drawn at all~~
  **Drawn 2026-09-30** for the base campaign, through the one mesh-in-menu
  seam `oag_game::preview` now shares - see "The flyer behind `Grid Selection`".
  Fury's eight cards and `Campaign Selection`'s pair followed the same day.
  Open from it: the card's own body and reflection, the glow and the
  tier-change swing.
- ~~The launch path is wired... but not driven live against an HD source~~
  **Driven live, 2026-09-21**, mouse-only under Xvfb :93 with `xdotool`
  (`cargo run -p oag-game -- data/images/hdfury-ps3-eu-dec.iso
  --autopilot`): `Main Menu` -> `RACE CAMPAIGN` -> `Grid Selection` (its own
  confirm rect, `hd_grid_targets`) -> `Cell Selection` -> click the already-
  selected hex (the pointer fix's own first live exercise, see "The stray
  hex outline..." above) -> `LOADING... VINETA K` (no ship picker, matching
  HD's own `race_box: None`) -> race genuinely started (window title `-
  race`, `TickClock` ticking, correct HUD/opponents/track). **Not driven to
  results** - this sandbox's render path is two orders of magnitude slower
  during a race than on the campaign screens (`race scene built in 107.6s`,
  then `741ms`-`8056ms` per frame vs. `10-25ms` outside a race), consistent
  with a software Vulkan fallback rather than a code bug; a full race would
  need on the order of two hours of wall clock at the observed tick rate,
  not spent this pass. `session::campaign::handle_campaign`/
  `launch_campaign_cell` received no HD-specific edit, confirmed once more
  by this walk working unmodified.
  **Driven to results, 2026-09-28**: with the HD render profile cut to
  `render_scale = 50` and MSAA, motion blur and shadows off, the same
  llvmpipe adapter ran the race at 60 ticks a second, and the walk reached
  `EndRace Results`, `EndRace Menu` and back to `Cell Selection` - see
  "Wipeout HD/Fury: walked live, end to end, 2026-09-28" below.
  **2026-09-28, `grid8_3_1` specifically checked on both sides, without a
  new RPCS3 race boot.** The two-orders-of-magnitude slowdown above is
  **this project's own** race render path, not RPCS3's - a fresh RPCS3 boot
  to a running race costs the same few minutes any other capture in this
  document does. This pass skipped a new one anyway because a pre-existing
  capture already had it: `data/reference/hd-capture/talons-matched/`
  (2026-09-13, the default Fury-campaign walk, same `grid8_3_1` this pass's
  own `browse` boot also landed on) carries both
  `screen-Cell-Selection.png` (`blitzed`, `EVENT 01/08`, `SINGLE RACE`,
  `TALON'S JUNCTION`, `VENOM`, `WEAPONS ON`, `LAPS 3`) and three in-race
  frames (`00.png`-`03.png`) whose own `NN.json` carries
  `"track": "Data\\Environments\\Talons_Junction\\track.rcsmodel"` - read
  from `TTY.log`'s own `Loading track model` line inside the *started*
  race, not the pre-launch screen - and whose HUD reads `LAP 1/3` and `POS
  x/8` (matching `grid8_3_1`'s own authored `AICount="7"` plus the player).
  So two of the four fields - **track and laps** - are measured from a
  launched race on the RPCS3 side, not only inferred from the selection
  screen's own text; **mode and class still come only from the selection
  screen** on both sides (the in-race HUD does not label either directly).
  On this project's own side, rather than drive a second race build (the
  slow path measured above), this pass read `launch_campaign_cell`
  (`crates/game/src/app/session/campaign.rs:287`, read-only - a different
  lane's own file), whose mapping for this cell is field-for-field:
  `race_mode_for_cell(cell.mode)` sends the authored string `"Race"`
  straight to `oag_race::Mode::SingleRace` (unit-tested,
  `crates/game/src/campaign.rs`'s own `the_seven_implemented_modes_map_onto_their_oag_race_mode`),
  `race_options.class = cell.class.clone()` keeps `"Venom"` verbatim, and
  `laps_override = cell.laps` carries `3` through unmodified for
  `SingleRace`. `race_options.track` resolves `"17_Track"` through
  `shell.track` to the same circuit `docs/formats/hd-frontend.md`'s own
  `17_Track -> Talons_Junction` measurement already names, matching
  `talons-matched`'s own `TTY.log`-sourced track string. Every one of those
  four values (`Race`/`Venom`/`3`/`Talon's Junction`) also reads identically
  at the *selection* screen on both sides - this pass's own
  `ours-cellselect-default.png` next to the RPCS3 `01.png`/`04.png` frames
  above, all four fields matching pixel-for-text. What this does **not**
  re-confirm is that `finish_launch`/`open_ship_picker` carry those same
  `race_options` through into a *started* race unmodified for this specific
  cell on this project's own side - only that the values reaching
  `race_options` are right; the 2026-09-21 walk already showed a *different*
  HD cell's launch reaching a
  genuinely ticking race with correct HUD/opponents/track, and nothing in
  the code path between the two cells differs.
- **The `Required`/`Required Previous`/`NextPoints` unlock-reason
  predicates are chosen, not measured**, on both which text shows and
  what number a raw `%d` template should carry - see the two sections
  above. An RPCS3 capture of a genuinely locked tier/cell would settle
  both at once.
- **The upper-case defect above is partially closed, 2026-09-21, from the
  render side rather than this crate's own.** `Confirm`/`Back`
  (`oag_ui_screens::campaign::footer`) and the per-row subtitle
  (`oag_title::HelpText`) now draw mixed case, through a second,
  `Default`-role atlas the menu stage loads beside its unchanged `menu`-role
  primary - see `docs/ui/menus-original.md`'s "Two faces, not one swapped
  for the other" section for the full mechanism and the measured fact it
  rests on (Pulse's `menu`/`Small` faces have no lowercase glyph art at
  all; only `Default` does). **Still upper-case**: every `n="default"`
  widget `oag_ui_screens::campaign::draw::text_draw` itself draws - `Speed class`,
  `Laps`, `Weapons`, `Points`, `Best` and their values, and by the same
  mechanism `Change Difficulty` two bullets up. One edit closes it:
  `text_draw`'s single `Draw::Text` literal becoming a role-aware
  constructor (`crate::frontend::Draw::in_role`, `Some("Default")` for a
  `"default"`-labelled `text.font`, matching what `footer.rs` and
  `menu::rows::draw_text_rows` already do) - a change to this crate's own
  `campaign/draw.rs`, outside the lane that found and fixed the mechanism.
  `NavigationLegend`'s own `FE_CONFIRM` shrink-to-fit (`Prompt::left_bound`/
  `align_right_to`, since removed, 2026-10-29: see the superseded note above) is now measured against the atlas it actually
  draws through rather than the wrong one - **on both paths**: the live
  session (`crate::app::menu_stage::MenuStage`'s own `default_atlas`/
  `default_measure`) and `--menu-page`/`capture.rs`, which had its *own*,
  separate `measure` closure still pointed at `menu_font` and was the
  reason the first live capture of this fix (`cellselect-usa-after2.png`)
  showed `Confirm` at roughly a third of `Back`'s size, sitting above the
  baseline - caught in review, not by this lane's own verification, and
  fixed in `crate::capture::run`'s own `campaign_page` call. Measured
  correctly now, `Confirm` **still shrinks, barely**: `pulse_text.fnt`'s
  own native width for `"Confirm"` is 41 native px against a 35px gap
  (`FE_BACK_BUTTON`'s `x` minus `FE_CONFIRM_BUTTON`'s `x` minus one
  glyph-width estimate minus two `GAP` constants, all four chosen) - a
  ~15% reduction, not the ~65% the wrong atlas produced. The face was
  the wrong thing to suspect for the overlap this fixed *before* this
  atlas fix landed; now that the face and the measurement are both right,
  the remaining, much smaller shrink is `GAP`/the glyph-width estimate's
  own numbers, still chosen rather than measured. Confirmed live,
  `cellselect-after3-footer-crop.png` next to the reference frame:
  `Confirm` and `Back` now match in size and sit on the same baseline.
- ~~Wipeout HD/Fury's own `Cell Selection` draws no `Confirm`/`Back` legend
  at all - a different lane's own thread.~~ **Done, 2026-09-25**:
  `oag_game::campaign::load_hd`/`load_omega` now call the same
  `read_footer` Pulse's own `load` does, pointed at
  `oag_hd`/`oag_omega::frontend::names::FRONTEND_ROOT` instead of Pulse's -
  the identical `NavigationController` shape lives on HD/Omega's own shared
  `Skin.xml` too (`Top FE Screen -> FE Screen ->
  BodgeScreenContainingNavigationController`, that literal name is the
  disc's own). Wired into `oag_ui_screens::campaign::hd::hd_cell_draw_list`'s new
  `footer_overlay` parameter, drawn on `Cell Selection` only - the same
  screen Pulse's own draws it on, and for the same reason: neither title's
  `CellMode_Definition.xml` authors a `NavigationButtons` gate on that
  screen, so there is nothing to read a narrower rule off. `Grid Selection`
  still does not draw it, matching Pulse's own scope. Confirmed live via
  `--menu-page cell-select` against `hdfury-ps3-eu-dec.iso`: `CONFIRM`/
  `BACK` both draw at the screen's own authored position
  (`hd-cellselect2.png`, not committed).
  HD's own ticker stays unbuilt - confirmed by direct read that its shared
  `Skin.xml` authors no `TextInfoIsAlwaysLast` viewport at all, so
  `TickerLayout::read` correctly answers `None` rather than there being
  anything left to wire.

## Wipeout HD/Fury: `--menu-page` stills match a real screen state, and the footer draws on all three, 2026-09-25

**Side-by-side pass**: `--menu-page campaign-select`/`grid-select`/`cell-select`
against `hdfury-ps3-eu-dec.iso` at 1280x720, next to the RPCS3 frames already
on disk from the 2026-09-14/09-21 passes above
(a scratch directory, not kept,
a scratch directory, not kept) - no new RPCS3 boot needed, the
existing captures cover all three screens once the settled (not mid-animation)
frames are used (`01-right-tap.png`/`01-l1-tap.png` for `Campaign Selection`,
not the corrupted `00-default.png` grabbed mid-transition).

**A capture-only bug, not a live-session one: `grid-select`/`cell-select`
showed `Event 01/16`, a state no real screen ever reaches.**
`crate::capture::campaign_page::campaign_page`'s HD arms read
`campaign.grids` whole - all sixteen, base `Wipeout HD`'s `grid0`..`grid7`
plus `Fury`'s `grid8`..`grid15` concatenated - because a still has no
`Campaign Selection` step to narrow it the way
`CampaignStage::open_grid_selection` always does before a live session ever
draws either screen. RPCS3's own frame reads `EVENT 01/08` (see "measured on
RPCS3" above); ours read `01/16`. Fixed in
`crates/game/src/capture/campaign_page.rs`: both arms now slice to one
campaign's own eight grids before building `GridSelection`/`CellSelection`,
defaulting to `Fury` when `campaign.grid_layout_fury` is `Some` (using that
layout, not the base campaign's `campaign.grid_layout`, for `Grid
Selection`'s own screen) and falling back to the base campaign otherwise.
`Fury` is picked because it is both the measured default
(`CampaignSelection::new`'s own `index: 0`, "The toggle" above) and the
campaign every RPCS3 reference frame on disk actually shows - a `--menu-page`
still is now directly comparable to those frames rather than to a
combined-16 state nothing on the real disc, or this build's own live
session, ever draws. **Capture-only**: the live `CampaignStage` path already
narrowed correctly before this change; a player was never shown `01/16`.
`crates/game/src/app/campaign_stage.rs`'s own `grid_layout()` already picks
`grid_layout_fury` the same way when `active_campaign == Some(Campaign::Fury)`
- the still-path fix mirrors that existing rule rather than inventing a new
one.

**The footer legend draws on `Campaign Selection` and `Grid Selection` too,
not `Cell Selection` alone.** The entry above ("Done, 2026-09-25") reads
"`Grid Selection` still does not draw it, matching Pulse's own scope" -
correct for Pulse (nothing measured that screen wanting it there), but this
pass's own RPCS3 frames say otherwise for HD specifically:
`rpcs3-campaign-selection/01-right-tap.png`/`01-l1-tap.png` both show
`NAVIGATION  Ⓧ CONFIRM  Ⓞ BACK` under `Campaign Selection`, and
`rpcs3-grid0-3-2/00-default.png` shows the same row plus a third prompt
(`CHANGE DIFFICULTY`) under `Grid Selection Fury` - the identical row `Cell
Selection`'s own frame carries. `hd_grid_draw_list`/`selection::draw_list`
(`crates/ui-screens/src/campaign/hd.rs`/`crates/ui-screens/src/campaign/selection.rs`) both
gained the same `footer_overlay: &[Draw]` parameter `hd_cell_draw_list`
already had, appended to `layers.chrome` right after the title the same way;
`crates/game/src/app/menu_stage.rs`'s `Selection`/`Grid` arms and
`crates/game/src/capture/campaign_page.rs`'s two HD arms all now pass
`campaign.nav_legend_draw(...)`/the already-computed `footer_overlay`
through, the same call `Cell`'s own arm already made. No ticker on either
screen, same reason `Cell Selection` has none (HD's shared `Skin.xml`
authors no `TextInfoIsAlwaysLast` viewport at all).

**Still not drawn, both sourced and left open rather than guessed at:**

- ~~The `Confirm`/`Back`/`Change Difficulty` glyphs themselves~~ - **fixed,
  2026-09-25**, and the `Change Difficulty` bullet's own premise was wrong -
  see "Wipeout HD/Fury: the footer's button glyphs, and the `GOLD MEDALS`
  denominator" below for both corrections.
- ~~`Grid Selection`'s own third prompt, `CHANGE DIFFICULTY`~~ - **not a real
  gap, 2026-09-25**: the RPCS3 frame this bullet was read off is `Cell
  Selection`, not `Grid Selection` - see the same section below. `Grid
  Selection` authors no `DifficultyButton` widget anywhere and draws
  `Confirm`/`Back` only, which is the disc's own answer.
- ~~**The 3-D flyer model behind `Grid Selection`/`Campaign Selection`**~~ -
  `Grid Selection`'s sixteen cards are **drawn, 2026-09-30**, see "The flyer
  behind `Grid Selection`" and "The two cards".

**Recaptured after the fixes above**, all HD, `hdfury-ps3-eu-dec.iso`,
1280x720, a scratch directory, not kept (not committed, game
content): `ours-campaign-select-v4.png`, `ours-grid-select-v4.png`,
`ours-cell-select-v4.png`. `cell-select-v4`'s own default cell now reads
`grid8`'s first entry (`19_Track`, `NitroBattle` mode) rather than `grid0`'s
- `class="NitroBattle"` on the `Speed Class` row is not a misread: `grid_08.xml`
itself authors `class="NitroBattle"` for this cell,
the disc's own value, read as-is rather than second-guessed.

Confidence 85: the `Event 01/16` reading and the RPCS3 footer evidence are
both directly observed (the captures named above, and the three RPCS3 frames
cited), not inferred; the `Fury`-default choice for a still with no
navigation state is **chosen, not measured** on the same terms
`CampaignSelection::new`'s own default already is.

## Wipeout HD/Fury: the footer's button glyphs, and the `GOLD MEDALS` denominator, 2026-09-25

**The `Confirm`/`Back`/`Difficulty` icon glyphs draw now, through a genuine
third GPU-side atlas.** `ControlTextConfirmButton`/`BackButton`
(`NavigationController`, the shared front-end root) and `Cell Selection`'s
own `DifficultyButtonIcon` all author `font="buttons"` -
`ps_buttons.fnt`/`PS_BUTTONS.fnt`. This build used to load no atlas for that
role at all, on the reasoning that a wrong glyph is worse than none per
`CLAUDE.md`'s "never invent" rule; that reasoning still holds, and what
closes the gap is loading the *real* face instead of a substitute for it -
`oag_ui::language::roles::BUTTONS`, resolved off every HD language plugin's
own `<Font><Values name="Buttons" ... Src="Data\FE\Fonts\PS_BUTTONS.fnt">`
slot (`docs/formats/hd-frontend.md`'s "`menu_font` is `None`, and that is a
measurement" section already had this - all 32 plugins on the disc declare
it, this pass is the first to load it). Loaded by
`oag_ui_screens::shell::fonts::load_buttons_font` into a *third* texture slot
(`oag_game::render::Renderer::set_buttons_atlas`, `MODE_BUTTONS_ATLAS` in
`ui.wgsl`) rather than reusing the one `face_atlas_slot` already spends on
`Title`/`Default`: a screen's own title (`Title` role) and its footer's
button glyphs (`Buttons` role) are on screen in the same frame, so one slot
cannot serve both.

**Verified against the disc before wiring it up, not after.**
A one-off read of the HD disc's
`PS_BUTTONS.fnt` through the same `Archives::read_font`
production uses dumps the codepoints this build actually asks it for:
`FE_CONFIRM_BUTTON`/`FE_BACK_BUTTON`/`DifficultyButtonIcon` (`ε`/`γ`/`δ`) all
carry real glyph boxes, and the atlas dump

shows exactly a circled cross, circle and square - matching RPCS3's own
`Ⓧ CONFIRM`/`Ⓞ BACK`/`⬜ DIFFICULTY (...)` shape for shape. The first attempt
at this probe read the *wrong* archive entry (`/data/fe/fonts/ps_buttons.gtf`,
picked by an unfiltered `.first()` over a substring match) and decoded a
plausible-looking-but-wrong 524,416-byte blob - a reminder that "it decoded
to something" is not evidence it decoded the right thing; see the probe's
own module doc for the correction.

**HD's own `CONFIRM` needed one more fix once its icon stopped being
excluded: it must not shrink-to-fit the way Pulse's did (the shrink was
removed on 2026-10-29, so every title now draws `CONFIRM` as authored).** Pulse's own
`Confirm`/`Back` glyphs sit close enough together at `menu`-role scale that
the word overlaps the back glyph, so `NavigationLegend::read` right-aligns
and shrinks `FE_CONFIRM` to fit between the two (`docs/ui/campaign-screens.md`'s
own earlier "not reachable" note on that). Once `FE_CONFIRM_BUTTON` stops
being excluded from `prompts`, that same block would fire for HD too -
moving `CONFIRM` off its authored `x="534"` to a shrunk, right-aligned
position RPCS3 never shows. Gated on the word's own authored `scale`, a
disc-authored fact rather than a title check this crate would otherwise
invent: HD's own `ControlTextConfirm` authors `scale="0.8"`
(`<Values idstring="FE_CONFIRM" x="534" ... scale="0.8">`), Pulse's authors
none (`1.0` by default) - the shrink block now only applies when
`scale > 0.99`.

**Correction to the "measured on RPCS3" section above: `00-default.png` is
`Cell Selection`, not `Grid Selection Fury`.** The 2026-09-14/09-21 passes
cited `00-default.png` as a corrupted
capture of `Grid Selection Fury` showing a third footer prompt,
`CHANGE DIFFICULTY`. Re-reading the same directory this pass: every *clean*
capture in it (`01-down.png`, `02-square.png`, `02-triangle.png`) is
unmistakably `Cell Selection` - the hex grid, the `blitzed` title, the
`EVENT TYPE`/`TRACK`/`SPEED CLASS` detail panel - and `00-default.png` itself
is the same layout, just corrupted by a comb-artifact capture, not a
different screen. `Grid Selection`/`Grid Selection Fury` author no
`DifficultyButton` widget anywhere in `CellMode_Definition.xml` at all (both
`DATA02`'s and `DATA06`'s copies checked directly), so the footer row this
build now draws there - `Confirm`/`Back` only - is the disc's own answer,
not a remaining gap.

**The footer's own third prompt reads `DIFFICULTY (<rung>)`, not the disc's
authored `"Change Difficulty"` string - a real, measured mismatch, left open
rather than guessed at.** Zoomed crops of the clean captures
(`02-square.png`'s own `difficulty-icon-zoom.png`, re-derived this pass as
`difficulty-icon-zoom.png`)
read `⬜ DIFFICULTY (NOVICE)` and, after a `Triangle` press,
`⬜ DIFFICULTY (SKILLED)` - composed at runtime from the current difficulty
rung, not the literal `string="Change Difficulty"`
`DifficultyButton` authors in `CellMode_Definition.xml`. The rung words
themselves are disc strings (`Easy`→`"NOVICE"`, `Medium`→`"SKILLED"`,
`Hard`→`"ELITE"`, `entries.xml`). **Not implemented this pass**: this build's
own `CellSelection::difficulty` also defaults to rung `1` (`SKILLED`) where
RPCS3's own fresh-profile default reads `NOVICE` (rung `0`) in the same
captures - two open mismatches on the same widget, named together rather
than fixing the text and leaving the default silently wrong, or vice versa.
`Cell Selection` still draws the disc's own authored `"Change Difficulty"`
string in the meantime, which is honest disc content, just not what RPCS3
shows at runtime.

**Both open mismatches fixed, `hd-difficulty` lane, 2026-09-28 (later the
same day).** `oag_ui_screens::campaign::hd::hd_difficulty_button_line` now computes
`RB_AI_DIF`/`RB_DIF (<rung>)` the same way `crate::campaign::draw::difficulty_button_line`
already does for Pulse, mode-gated per `docs/ghidra/functions/ps3-hdfury-eu/race-campaign.md`'s
`CellSelection_UpdateDifficultyButton_q` finding; `CellSelection::difficulty`
now defaults to `Difficulty::Easy` on HD (`with_default_difficulty`, wired
from both the live session and the `--menu-page cell-select` still), Pulse's
own `Medium` default untouched. **The default is now measured on a
genuinely fresh profile**, not the non-fresh one every earlier pass on this
page had: `~/.config/rpcs3/dev_hdd0/home/00000001/savedata/` verified empty
before boot, `scripts/rpcs3-drive.py capture --nav-shots`' settled arrival
frame (no `DifficultyButton` press, no comb-artifact risk) reads `AI
DIFFICULTY (NOVICE)` on `grid8_3_1` - confidence 90, corroborating rather
than superseding the `Race`-mode `RB_AI_DIF` reading above. See
`docs/ghidra/functions/ps3-hdfury-eu/race-campaign.md`'s "The TOC-xref trap"
section for the Ghidra side, including why the `RB_AI_DIF`/`RB_DIF` call
site itself was not found this pass.

**Pulse's own sibling mechanism is fixed, `pulse-cellsel` lane, 2026-09-28 -
a related but not identical fix, not reusable here as-is.** Pulse's
`CellSelection_Update` (`0x088d6430`) builds an analogous runtime template
for the identical `DifficultyButton` widget, but the wording differs on
every axis this HD reading names as open: the label reads `"AI difficulty"`
(`RB_AI_DIF`, the bare-lowercase idstring `Single Player`'s own `Difficulty`
row already authors), not `"DIFFICULTY"`; the rung words are Pulse's own
bare `"Easy"`/`"Medium"`/`"Hard"` idstrings, not HD's `entries.xml`
`Novice`/`Skilled`/`Elite`; and Pulse's own fresh-profile default is
measured at rung `1` (`Medium`) via `Profile_SetDifficultyRC(profile, 1)`, not
`0`. See
`docs/ghidra/functions/psp-pulse-usa/race-campaign.md`'s "The `DifficultyRC`
persisted rung" section - a real decompile now exists for the *shape* of
this mechanism (a getter/setter pair over a hashed profile record, a
`CellSelection_CommitSelection`-time persist), which the next HD pass on
this widget's own bare `"DIFFICULTY"` idstring and default-rung mismatch can
use as a structural reference without assuming either title's exact wording
or default carries over.

**Correction, 2026-09-28, two parts.**

First: this reading holds for `grid8_3_2` (`Eliminator`, The Amphiseum)
specifically, not every cell. The cell this section's own captures used
authors an `Elimination`-family target triple (`TARGET 200 (<rung>)`); a
`Race`-mode cell reads differently. `grid8_3_1` (Fury's default cell, Single
Race, Talon's Junction) reads **`AI DIFFICULTY (<rung>)`** - the extra `AI`
confirmed across two independent boots, this project's own 2026-09-28 pass
and a pre-existing 2026-09-13 capture
(`data/reference/hd-capture/talons-matched/screen-Cell-Selection.png`) - not
a clipped crop of this section's own frames (re-checked at a wider crop
directly). See `docs/ui/campaign-screens.md`'s "Which block is which
difficulty" section (2026-09-28, above this page) for the full three-boot
account.

Second, and this corrects the paragraph above rather than just extending
it: **both `"DIFFICULTY"` and `"AI DIFFICULTY"` are authored string-table
entries, not runtime-only text.** `psarc_grep`-ing `DATA04.PSARC`'s
`/data/plugins/languages/american/entries.xml` directly turns up
`<entry id="RB_DIF" string="DIFFICULTY">` and `<entry id="RB_AI_DIF"
string="AI DIFFICULTY">` as two distinct idstrings - so the earlier claim
that the bare word was "not authored as a string-table entry anywhere this
build has read" was wrong; only the `"(<rung>)"` suffix composition is
runtime text, not the words themselves. `DifficultyButton`'s own widget in
`CellMode_Definition.xml` still authors one unconditional literal
(`string="Change Difficulty"`, checked directly on `DATA06`'s copy, no
`<Entry>` redirect near it) - so the choice between `RB_DIF`/`RB_AI_DIF` is
made by the executable at draw time, keyed on something this pass did not
trace, not by an XML-authored per-mode string swap the way `hd_target_title`
already is for the `TARGET` header.

The same `entries.xml` also carries `UPDATE_ANNOUNCEMENT`'s own text, which
plausibly explains the split rather than just describing it: `"Update 1.20
introduces new Novice, Skilled and Elite difficulty options to the campaign
for all Time Trial, Speed Lap & Zone events... Rather than having difficulty
options for just Single Race and Tournament events in campaign, it is now
possible... to select Novice, Skilled or Elite difficulty options for all
events"` - i.e. `AI DIFFICULTY` (opponent skill, `MAN_1_CAM_4`: `"press the
Square button to adjust the difficulty level of your opponents"`) is the
original, `Single Race`/`Tournament`-only mechanic, and bare `DIFFICULTY`
is the later addition covering every other mode's own target-threshold
rung. `Eliminator`/`NitroBattle` reading bare `DIFFICULTY` fits this reading
(not itself named in that announcement string, but sharing the
target-threshold shape with `TimeTrial`/`SpeedLap`/`Zone`) rather than
contradicting it - not confirmed against a `TimeTrial`/`SpeedLap`/`Zone`
capture this pass, which would be the direct check.

**The `GOLD MEDALS` denominator is closed - `87` for `Wipeout HD`, `80` for
`Fury`, both exactly a campaign's own total cell count.** RPCS3 reads
`"0 / 87"` beside the `HD` flyer and `"0 / 80"` beside `Fury`'s
(`01-right-tap.png`/
`01-left-tap.png`) - two different numbers, one per campaign, which is what
an earlier pass's own note ("this build's own parse of `DATA00`'s eight Fury
grids totals 80 cells, a gap this pass does not explain") missed: it read
only the `HD`-side capture (`87`) and never the `Fury`-side one (`80`)
sitting beside it in the same directory, so a *correct* count on the *wrong*
side read as unexplained. Every campaign cell carries exactly one `<Gold>`
target, so a campaign's total possible gold medals is exactly its own cell
count - `grid.cells.len()` summed across the campaign's own eight grids
(`oag_game::main::campaign_stage::CampaignStage::campaign_gold_medal_totals`),
no invented denominator and no title-carried table. `selection::draw_list`
now draws `{earned} / {total}` instead of a bare numerator.

**Closing it surfaced a real, separate bug: `grid_04.xml`'s own `<Values>`
tag is missing a `>` on the disc, in all three of its copies, and this
build's own XML reader used to drop the whole grid because of it.** Before
this pass, `Wipeout HD`'s own total read `77`, not `87` - ten cells short,
exactly `grid4`'s own count. `grid_04.xml` authors
`<Values RequiredPoints="22" ... RotY="-0.5"</Values>` (no `>` before
`BillboardName`'s value ends), and `oag_tables::fexml::parse`'s tag scanner,
looking only for an unquoted `>`, ran straight past the missing one and
stopped at the real `</Values>`'s own - merging `Values`'s attributes,
`</Values`, and no `>` in between into one never-closed opening tag, so every
one of `grid4`'s own ten `<PI_Cell>` elements became a child of the dangling
`Values` node instead of `PI_Grid`. An earlier pass found this exact defect,
correctly, and **chose not to fix it** - reasoning that recovering the
intended cell boundaries without knowing whether the original tolerates the
same break would be guessing, not reading what is there. RPCS3's own `"0 / 87"`
answers that open question directly: the original's own parser does
tolerate it, since `87` is only reachable by counting all ten of `grid4`'s
cells. So `oag_tables::fexml::tag_end` now recovers the same way: an
unquoted `<` also ends a tag, one character short of it - see that
function's own doc for the mechanism, `crates/tables/src/fexml/tests.rs`'s
`an_unquoted_lt_ends_a_tag_one_character_short_of_it`/
`a_stray_double_lt_does_not_panic` for the synthetic pins, and
`crates/hd/tests/campaign_grids_ground_truth.rs`'s
`the_precedence_resolved_campaign_is_sixteen_grids_mixed_schema`/
`every_grid_file_on_every_archive_parses` for the real-disc ones (`grid4` =
10 cells, `DATA02`/`04`/`06` each total 87). A blast-radius check

found the identical shape recurring in `stats_definition.xml`'s and
`endrace_definition.xml`'s own `<Values ... RotY="-0.5"</Values>`
trophy/rank-model blocks (all three HD archives that carry either file) -
not a one-off typo, the same authoring tool's own repeated mistake - so the
fix is general rather than special-cased to `grid4`.

**Not fixed this pass, named rather than silently left stale:**
`oag_ui_screens::endrace::hd`'s own `text_draw` (a different function from
`oag_ui_screens::campaign::draw::text_draw`) has no `face_role` check at all, so
`EndRace Results`/`Rewards`/`Menu`'s own `ControlTextConfirmButton`
(`font="buttons"`) still draws nothing even though a `Buttons`-role atlas
now loads - see `docs/formats/hd-endrace-screens.md`'s own table and
`oag_ui_screens::endrace::hd::hd_results_draw_list`'s doc for the gap. Whether Omega
also declares a `Buttons` slot is unverified this pass -
`data/images/omega-ps4-eu.pkg` is a raw PS4 package, not directly openable
the way the decrypted PS3 ISO is (`no ISO 9660 primary volume descriptor
found`; the day-one patch's own `data09.psarc` would need extracting first),
and that was not attempted here.

Confidence 90 on the glyph verification (a disc-read atlas dump compared
directly against the codepoints this build's own footer resolves, plus the
RPCS3 shape match); confidence 90 on the `00-default.png` correction (every
clean frame in its own directory reads unambiguously as `Cell Selection`,
and both `Campaign Selection` archives' own `CellMode_Definition.xml` were
read directly to confirm `Grid Selection`/`Grid Selection Fury` author no
`DifficultyButton`); confidence 95 on the `GOLD MEDALS` denominator and the
`grid4` fix (both sides' own RPCS3 captures read directly, the raw disc
bytes read directly through the live archive reader rather than a cached
dump, and the corrected counts pinned by a ground-truth test against the
real disc).

## Wipeout HD/Fury: walked live, end to end, 2026-09-28

**The whole campaign path now runs in a live session on HD, not only as
`--menu-page` stills.** Xvfb `:93` (1280x720), `hdfury-ps3-eu-dec.iso`,
release build, `--autopilot --no-audio`, `WAYLAND_DISPLAY` unset, an
isolated `XDG_CONFIG_HOME` (`window_size = "1200x680"`, the HD render
profile cut to `render_scale = 50` with MSAA, motion blur and shadows off;
the adapter is llvmpipe, `renderer: vulkan: llvmpipe` in the log, and at
these settings the race ran at 60 ticks a second). Input was the
keyboard through `xdotool keydown`/`keyup` with a 120 ms hold after
`xdotool windowfocus --sync` - the earlier pass's delivery gap did not
reproduce. What a player sees, screen by screen (two or more frames each):

1. **`Main Menu`**: the `<HorizMenu>` strip, `RACE CAMPAIGN` highlighted.
   Enter opens the campaign.
2. **`Campaign Selection`**: `CAMPAIGN SELECT`, `CAMPAIGN MODES`, the two
   boxes `FURY CAMPAIGN` (`0 / 80`) and `HD CAMPAIGN` (`GOLD MEDALS`,
   `0 / 87`), the white selection frame on Fury first. `Right` moves the
   frame to HD, `Left` back.
3. **`Grid Selection`** (HD): `Event 01/08`, `POINTS ACHIEVED 00/06`,
   `TOTAL POINTS AVAILABLE 000/018`, the point-cloud flyer. On Fury:
   `00/07`, `000/021`, a different flyer. **Superseded 2026-09-30**: those
   are this build's own fractions, which RPCS3 does not show - it reads bare
   numbers (`0`, `18`), and the flyer is a flat card now drawn for the base
   campaign; see "The flyer behind `Grid Selection`".
4. **`Cell Selection`** (HD `grid0`): `Single Race`, `VINETA K`, Venom,
   weapons on, 3 laps, `0/3` points, best `NONE`, the three target medals,
   `10 MORE POINTS NEEDED TO UNLOCK:`, footer `AI DIFFICULTY (NOVICE)`. On
   Fury: Talon's Junction, `0/21`, `12 MORE POINTS`.
5. **Enter launches straight into the race - no `Team Selection`.** The boot
   logs `selection screens: track unread, ship unread` on HD, so
   `Session::open_ship_picker` returns `false` and `launch_campaign_cell`
   takes its no-picker fallback. The race flies `settings.race.team`
   (`Assegai` here), which the RACE page's TEAM row sets. **Closed
   2026-09-29**: the original does show one, and this build now does too -
   see "Wipeout HD/Fury: `Team Selection`, 2026-09-29" below.
6. **The race**: 8 craft on Vineta K, the HD HUD, 60 ticks a second. The
   autopilot finished 5th.
7. **`EndRace Results`**: `RESULTS`, `5TH PLACE`, the standings grid
   (`1.51.65` .. `1.54.95`, the player's row highlighted red, `-` for the
   two craft still racing), the `LOYALTY` header and its empty bracket,
   `CONFIRM`. It matches the existing `--menu-page endrace-results`
   capture, including the near-invisible white `POS`/`TIME` headers on the
   light panel. The grid's 8th row sits over the panel's dark footer bar.
8. **Enter goes to `EndRace Menu`** - `Rewards` is skipped, as HD's own
   `EndRaceMenuRedirect` authors (`docs/ui/endrace-screens.md`). `MENU`,
   `RACE AGAIN`, `RETURN TO GRID`, `VIEW RESULTS AGAIN`, `CONFIRM`. **The
   rows are white on the light, see-through panel over a bright race
   scene, and no row shows a visible cursor**, so a player cannot tell
   which one Enter will pick.
9. **Enter (the default row) is `RETURN TO GRID`**: back on `Cell Selection`
   for the same event, the backdrop still animating. `records.toml` gained
   the HD race record and `[[campaign]] cell = "grid0_3_1"
   last_difficulty = "easy"`. No `[[loyalty]]` row, which is correct: HD's
   loyalty law is not recovered and the Rewards screen that banks it is
   never entered. (Superseded 2026-10-02: the law is recovered and a race
   launched with a team banks on `Results` - `endrace-screens.md`'s HD section.)
10. **Back, Back** returns through `Grid Selection` to `Campaign
    Selection`, with the frame still on HD.
11. **Cursor persistence on Fury**: `Down` to the Eliminator cell (The
    Amphiseum, `TARGET 200 (NOVICE)`, footer `Difficulty (NOVICE)`), Back,
    Enter - the cursor came back on the Eliminator cell. That is our
    `CellCursors` (now the shared `CellCursor`, see "Where the cursor lives"), still **chosen, not measured** on HD.

Screenshots are under `h*.png`
(gitignored, game content). Left open by this walk: the `EndRace Menu`
cursor's visibility on HD, the 8th Results row overlapping the footer bar,
and whether HD's original has a ship screen on the campaign path.

## Wipeout HD/Fury and Omega: Ship Select and Track Select chrome, 2026-10-27

Lane `hd-select-chrome`, against `hd/menu-ship-select` and `hd/menu-track-select`
(RPCS3, Safe Area 96 %). Mean grey 10.63 -> 10.63 and 12.39 -> 12.37: the items
are a few hundred pixels each, so the figure barely moves; each was read at 8x
against the original at its box.

| Element | Where it comes from | Result |
| --- | --- | --- |
| Panel corner marks | `<Bracket corner="true">` (`Colour` `HD_Grey`), `cell_brackets::draws` | drawn on both screens. **`corner2.gtf`'s own corner is bottom-left**: the shared draw had it top-left, which drew every top mark turned over on Cell Selection too (found on Ship Select at 8x; fixed for all three screens, `cell_brackets` doc) |
| `▸` before SPEED/THRUST/HANDLING/SHIELD/LOYALTY and the RECORDS header | `arrowcolor` on an `unselectable` block, drawn in `NonSelectable_Arrow_HD.gtf` 21 units in, centred | drawn. **Art chosen from the file's name, place measured** (one frame, pixel-level match); the executable's draw for an unselectable block is unread (`Block_MakeSelectable` is the 32x32 `HD_options_arrow` selectable path) |
| LOYALTY value | `Slide_4`/`Nobble_4`/`Label_4` and the records store's team total | the total through `%03d` and the bar at `total / 100000` of the block, read off the update (`team-selection-loyalty.md`, 2026-11-13); a fresh profile prints `000` with the nobble at the bar's left end. Test: `hd_ship_select_shows_the_highlighted_teams_loyalty_total` |
| `CIRCUIT LENGTH`/`RACE DISTANCE` `4.4KM`/`13.2KM` | measured off the circuit's own spline | already drawn: the pair recorded `race.track = 01_Vineta_K` (the environment directory) where HD's circuit id is `01_Track`, so the capture selected no circuit and kept the dash. `scripts/rpcs3-hd-menu-pair.py` fixed; a pair recorded before needs `ours.race.track` set to `01_Track` |

Not done, with where it was looked for: the page `Squares` (empty `<Item>` in
both files, filled by screen code that was not read); the circuit thumbnail is
the `FlyByMovie` (`Loading_Icon.bik` authored, the environment's
`fe/preview.bik` by code; drawn since 2026-11-19, "The fly-by, drawn" below);
the `UnlockNobble0..4` hearts (two dim hearts beside `000` on Feisar): the placing law is read (`team-selection-loyalty.md`) but the thresholds' source is not; the `middle="true"` marks.

Omega: **ported**. Its Ship Select goes through the same `picker::hd` path and
shows the corner marks, the arrow and `000` on a `--menu-page ship-select`
frame (`omega_reads_its_own_team_selection` still passes); no RPCS3-equivalent
Omega frame of this screen was compared.

## Wipeout HD/Fury: `Team Selection`, 2026-09-29

**The original shows a ship screen between `Cell Selection` and the race,
and this build now reads it off the disc and walks it.** Confidence **95**
that the screen is on the campaign path, from four independent lines:

1. **`TTY.log`'s own screen sequence.** `docs/reverse-engineering/rpcs3-debugger.md`'s
   cold-boot table (measured 2026-08-19, every step the default row) reads
   `Cell Selection` -> `Team Selection` -> `Launch Game`.
2. **Captures of the screen itself on that path.**
   `scripts/rpcs3-drive.py capture --nav-shots` photographs each screen
   `TTY.log` names; the Fury-campaign default walk left a
   `screen-Team-Selection.png` on two cold boots
   (`data/reference/hd-capture/talons-matched/`, see
   `docs/reverse-engineering/rpcs3-capture.md`) and on the fresh-profile
   boot.
3. **The authored redirect.** Both copies of `CellMode_Definition.xml`
   (`DATA02`, `DATA06`) give `Cell Selection` a `Cell Mode Redirect Team`
   whose `Default` is `goto="Team Selection"`; the `Launch Game` redirect
   beside it is disabled (spelled `<aRedirect>`) under the comment "removed
   this since we're not having forced or suggested ship anymore, so always go
   to the team selection screen after grid select".
4. **Which file is live.** `DATA00`'s `skin.xml` - the served front-end
   root (`docs/formats/hd-frontend.md`) - includes
   `SrcRel="Team_Selection_Definition.xml"`, which only `DATA06` carries,
   and does not include the older `Selection_Definition.xml` that
   `DATA02`/`DATA03`/`DATA05` carry (whose own `Team Selection` is therefore
   dead data on this pressing).

### What the file authors

`Team_Selection_Definition.xml` nests three single-screen children
(`Team Selection`, `Team Selection Player 1`/`Player 2`) inside `Team
Selection Top Level`, which holds every widget. The single-player child holds
only the `RC_SHIPSEL` title ("SHIP SELECT") and two redirects: `TeamRedirect`
(`Main Menu->Mode == FE_ONLINE` goes to `GameLobby`, else `Team Launch
Transition`, which goes to `Launch Game` after 0.7 s) and `TeamRedirectBack`
with no `goto`. The parent's widgets, with their `Item` offsets folded:

| Widget | Where (1920x1080) | Drawn here |
| --- | --- | --- |
| `MiniText` `RC_CHOOSE_TEAM` / `RC_NAV_TEAM` / `RC_SHIP_MODEL` / `OPT_STATS` | (160,140) / (160,336) / (705,140) / (705,833) | yes, bullet and text |
| `Bracket` x3 (team, hex grid, ship model with `middle`) | (160,170) 506x156 / (160,366) 506x600 / (705,170) 1052x650 | no - rects only, for layout and pointer |
| `LogoOutline` images and fills | around (160,170) | yes |
| `Logo` (no `src`) | (160,185) 512x128 | yes, the team's own `Data\Ships\<team>\FE\Logo.gtf` |
| `HexSelection` 5 cols x 7 rows | offset (272,395) | yes, see "The `NAVIGATE TEAM` honeycomb" |
| `Model name="ShipModel"` | `OriginX=1220 OriginY=412 z=-24 RotX=0.4 RotY=-0.5` | no (read, not drawn) |
| `Block` `Slide_0..3` (`RC_SPEED`/`RC_THRUST`/`RC_HANDLING`/`RC_SHIELD`) with `Nobble_N`, `Label_N` | from (705,858) | yes, the stat bars |
| `Block` `Slide_4` `ER_LOY` with nobbles | (1250,770) | box and label only |
| `Padlock`, `Unlockcondition`, `LiveryString`, `netLobby*` | - | `LiveryString` only, see below |

`RC_NAV_TEAM` ("NAVIGATE TEAM") is in `DATA06`'s English `entries.xml` and
in none of `DATA02`..`DATA05`'s, so the reader overlays the file's own ids
from `DATA06`'s copy where the served table lacks them
(`oag_game::campaign::hd_data06_strings`), the same shape `Campaign
Selection`'s overlay already takes.

### The ratings are per model, confidence 90

HD authors `<FE speed thrust handling shield>` on each `PI_TeamModel`
(`DATA00`'s `Data\Plugins\Frontend\Definition.xml`), in half points, not
on the team the way Pulse does. The screen prints each as tenths, three
digits: the settled `racebox` frame reads Feisar `070`/`080`/`100`/`080`,
which is its `normal` model's `7/8/10/8`, and the fresh-profile campaign
frame reads `080`/`085`/`080` for speed, thrust and shield, which is its
`concept1`'s `8/8.5/8` and not `normal`'s. So the ratings follow the
selected model, and the fresh-profile campaign default is `concept1` -
consistent with `rpcs3-capture.md`'s own finding that a Fury-campaign race
flies the `concept1` livery. Two frames, one team: 90, not higher. **What
this does not show** is that the original always races what its screen
selects: `rpcs3-capture.md` records a `racebox` walk whose screen showed the
classic hull while the race flew `concept1`. The fresh-profile default is
settled by "Walked on RPCS3 with the input pressed, 2026-09-29" below.

The seven `HexSelection` rows match `PI_TeamModel` file order (`chrome_c1`,
`nitro`, `concept1`, `normal`, `SKIN1`, `SKIN2`, `chrome`): on the
fresh-profile frame the only two rows with a ship icon rather than a padlock
are the third and fourth, the two models with no `<Unlock>`. Confidence
**70** (one frame, and the icon art is the widget's own). Since 2026-11-14
this build offers all seven, each when its own `<Unlock>` row holds, a
re-liveried model by its directory suffix plus livery folder (`_c1@livery4`
for `chrome_c1`): [race-setup.md](../formats/race-setup.md#hd-era-model-unlocks).
A fresh profile opens exactly the two rows the frame shows.

**The stat bar, measured off the settled frame**: each block is split where
its nobble sits (`0.69`, `0.79`, `1.0` of the block for `070`, `080`, `100`);
left of it the inside is `102/255`, right of it `65/255` over the black page.
Those are `HD_Grey`'s `150` and the block's own `AlwaysSolidColor`'s `100`
each through `Block_Render`'s translucent two-pass fill (`x 0.676`, see
`crate::menu::block`). How the widget composes the two is unread; this build
fills the two halves side by side and draws the border once over both
(`oag_ui::menu::block::draw_split_fill`, chosen).

### Walked on RPCS3 with the input pressed, 2026-09-29

`scripts/rpcs3-drive.py`'s session with a scratch walk that taps `right`,
`down`, `up` and `left` and photographs after each press (isolated
`XDG_CONFIG_HOME`, `Xvfb :94`, muted; shots and the script in
a scratch directory, not kept). Two boots on a **fresh profile**
(`savedata` empty, `EpilepsyWarning` and `FirstPlay` answered), one on the
old save of 2026-09-21.

- **Axes, confidence 90**: `Right`/`Left` step the team (Feisar -> Qirex ->
  Piranha), `Up`/`Down` step the model row of the `NAVIGATE TEAM` hex
  column (the highlight moves down one hex; the stat digits change in
  step). Racebox and the Fury campaign alike. The former "chosen, not
  measured" reading was right.
- **The model row survives a team step, confidence 90**: on the fresh
  campaign boot `Right` from Feisar's `concept1` landed on Qirex's
  `concept1` (`085`/`080`, the red overhang bars), and `Down` from there on
  Qirex's `normal` (`080`/`070`, `8/7/8/9`), both matching `DATA00`'s
  `PI_TeamModel` `<FE>` rows. This build restarted the livery on every team
  step; it now keeps it (`Picker::land_on`).
- **A fresh profile opens on `concept1`, on both routes, confidence 90**:
  the third `HexSelection` row highlighted and Feisar reading `080`/`085`/
  `*`/`080` on a fresh boot of the Fury campaign and again on a fresh boot of
  Racebox (three fresh-profile frames with the earlier `rpcs3-fresh-default`
  one). The disc authors no default: `Team_Selection_Definition.xml` and
  `CellMode_Definition.xml` (`DATA06`) carry no model, livery or default
  attribute, the `Cell Mode Redirect Game` that once forced a ship is the
  disabled `<aRedirect>`, and the first unlocked `PI_TeamModel` in file order
  is `concept1` (`chrome_c1` is `<Unlock locked="true">`, `nitro` needs
  `grid8`), which fits but is not a proven rule.
- **A profile that already holds a save opened elsewhere**: the same disc,
  the old 2026-09-21 save, campaign and Racebox both opened on `normal`
  (`070`/`080`) - and `rpcs3-capture.md`'s 2026-09-13 note of a "fresh"
  Racebox opening on the classic hull was very likely that. So the original
  remembers something per profile; **what, where and when it is written is
  unread** (a plain `Back` and re-entry within one boot reopened on
  `concept1` again, which says nothing since the first press had landed on a
  locked row).
- **This build**: `oag_game::settings::Race::opening_variant` opens Ship
  Select on `_c1` (`Fury Concept`) on HD while `race.variant` is empty and
  `race.variant_chosen` is false; the flag is set by stepping the model
  on Ship Select, not by a Confirm that keeps what the screen
  opened on, and persists in the config, so a deliberate classic
  hull sticks. "Never picked" as the definition of a fresh profile is
  **chosen, not measured**. Not done: the original's fresh profile also
  opens on **Feisar**, the first team; this build opens on
  `settings.race.team` (`assegai` by default).

### Chosen, not measured

- **The livery order**: this build cycles three variants (`HD`, `Fury
  Concept`, `Fury Nitro`), not the original's seven rows, and wraps; see
  the RPCS3 section below for what was measured about the axes.
- **`LiveryString`** shows the selected variant's label (`HD`, `Fury
  Concept`, `Fury Nitro`) when the team offers more than one. The widget is
  authored empty and filled by code this build has not read; it stands in
  for the hex row the original highlights, which is not drawn.
- **Back** returns to `Cell Selection` on the same cell and difficulty rung
  (`Session::reopen_cell_selection`) - `TeamRedirectBack` authors no
  `goto`, which reads as "back to the screen it came from". Pulse's own
  ship-screen Back still reopens `Grid Selection`, unchanged.
- **Pointer**: the `CHOOSE TEAM` frame's left/right halves step the team,
  the `NAVIGATE TEAM` frame's top/bottom halves the livery, the `SHIP MODEL`
  frame confirms, the secondary button backs out
  (`oag_ui_screens::picker::pointer`'s `hd_targets`).
- **The RACE page's START** opens `Track Creation` first and this screen
  after it (not in Zone), see "Wipeout HD/Fury: `Track Creation`, 2026-09-29"
  below.
- **The heading scale** (`0.45` of the menu face, a 14-unit bullet, text 20
  units right of it) is read off the frame by eye.

### The fly-by, drawn (2026-11-19, `hd-track-flyby`)

**Claim: true.** The `CHOOSE CIRCUIT` panel plays the selected circuit's
`<environment>\FE\preview.bik` (352x256, 600-625 frames at 59.94 Hz, ten seconds,
no audio on the twelve base circuits; `bik.md`). On `hd/menu-track-select` the
thumbnail box's mean absolute difference against the original fell from 59.6 to
2.5 (RGB, 250x162 px at 1920x1080, ours drawn at the fitted frame 510), and the whole pair's mean grey from 5.84 to
4.65 (confidence 90 for the clip and its place: one frame, the picture is
Vineta K's own footage to a few grey levels).

- **Which file.** The widget authors `Loading_Icon.bik`, as the loading screen's
  mode panel authors a placeholder; the frame shows the circuit's own footage.
  Every one of the 602 frames of Vineta K's `preview.bik` was scored against the
  frame's box: the best is 510 (mean abs 3.82), the next 509 (4.05), the median
  frame 79.4, frame 0 160.2. A sharp, unique minimum, so the file, the BT.601
  limited-range conversion and the box are all right.
- **Where.** The picture is at (518,204)-(768,367) px in the 1920x1080 frame at
  Safe Area 96, which is (500,190) 260x170 in the layout's units
  (`px = 0.96 u + 38.4`, `0.96 v + 21.6`). The XML's `Item` (160,170) would put it
  at (660,360): the original draws a `Movie` at its own `X`/`Y`. The picture is
  stretched to the box (352x256 into 260x170: 1.375 into 1.53). Measured on one frame.
- **How ours plays it.** `oag_game::app::picker_stage::fly_by` opens the clip on a
  thread through `oag_game::clip` (the loading screen's mode-icon opener, now shared:
  `libavcodec` as it plays, `Feed` looped), pumps the frame due at the
  clip's own rate, and uploads it into a plane set of its own in the renderer
  (`Renderer::set_fly_by`; the front end's one video pipeline is sized from the boot
  movie, 1920x1080 on HD). The panel is a `Draw::Video` of `Video::FlyBy` from
  `picker::hd::track::body`, moved inside the Safe Area like the widgets (a
  `Draw::Video` of another source is a picture behind them and is not), and drawn only once the planes
  hold a frame. A selection change restarts the clip from frame 0 and draws
  nothing until its first frame (**chosen**: the restart is not measured).
  Which circuits have a clip is title data: `oag_title::FrontEnd::circuit_fly_by`.
- **The frame of a still.** `--menu-movie-frame N` shows frame N of the clip on a
  Track Select page (it is the page's movie frame, as on Pulse's backdrop). The pair
  is pinned with `scripts/compare-menu-movie-phase.py --fly-by-clip <preview.bik>
  <pair dir>`, which scores every frame over the box and records
  `original.fly_by_frame` on the pair: **fitted to the picture, not read from the
  emulator's frame counter**. The widget's counter (the Bink widget's current frame
  in RPCS3 RAM) was not located: the Movie widget's struct is unread
  (`loading-screen.md` reads only the quad it draws), so the route is a fit, good to
  one frame (510 against 509).
- **First view of a circuit.** The clip decodes in process as it plays
  ([ADR-0105](../architecture/adr/0105-movies-decode-in-process-as-they-play.md)): 352x256 Bink at 3,137 frames a
  second on x86-64 and 3,021 on a Galaxy S21, so the panel's wait is the archive
  read. Before that it was transcoded to lossless AV1 on first view (29.6 to 44.4 s
  cold, 2026-11-19) and `--prefetch` converted the sixteen clips ahead.
- **The sound.** The four Zone circuits' clips carry a track; ours plays none.
- **Omega: checked, differs.** Its `Track_Selection_Definition.xml` (`data09`)
  authors the same `FlyByMovie` at the same X/Y with `Loading_Icon.bik`, but no
  environment of the merged `data00..data09` carries a `preview` file in any
  container (census of every `FE` folder; `oag_title::FrontEnd::circuit_fly_by` is
  `None`), so the panel draws nothing there. What its frame shows in that box is the
  `TrackPreview` image (its `fe/track0N.gnf` stills), unwired: **open**.

### Not drawn, and why

- **The 3-D ship.** The `ShipModel` pose is read. HD's per-team `screen.xml`
  names `<team>\ship_FE.vex`, which no HD archive carries; the race hull
  (`ship.vex` + `ship.rcsmodel`) is not reachable from the preview path, so
  the `SHIP MODEL` frame is empty. The biggest thing still missing.
- **The hex grid** (`HexSelection`): drawn since 2026-10-08, see below.
- **The unlock condition text** - not drawn. The bracket corner marks, the loyalty value and the
  honeycomb's padlocks have landed since.

### The `NAVIGATE TEAM` honeycomb, 2026-10-08 (hd-ship-select)

`HexSelection` authors only a shape and colours (`columns="5" rows="7"`,
`HexCol 0x64808080`, `HexColFade 0x32808080`, `SelectedColumnCol 0x64ff0000`,
`SelectedLockCol 0xff808080`, `SelectedLockColFade 0xff242424`); the art is
the front end's own. Drawn by `oag_ui_screens::picker::hd::hex`:

| Piece | Source | Confidence |
| --- | --- | --- |
| cell | `Data\FE\Images\Hexagon_HD_Faded.gtf` (72x62 art in 128x64, alpha 221), a 92x80 quad over 74x64 texels (`ship-select-ring.md`, "The cells") | 90 |
| cursor ring | one quad of `Hexagon_HD_THICK_OUT.gtf` (92x80 units, UV 74x64 texels) pulsing white to `HD_Blue` to black, wired from `ship-select-ring.md`; the older band reading is superseded, see "The cursor ring" below | 85 (law), pulse zero point unread |
| padlock | `Data\FE\Images\hexlock_HD.gtf` (the widget class's own), its 75x64 texel window on the 92x80 quad; `SelectedLockCol` on the selected column, ramped across each other column from `SelectedLockColFade` (`ship-select-ring.md`, "The cells") | 90 |
| model icon | `<modellocation>\FE\thumb<LiveryNumber>.gtf` - `Feisar_c1\FE\thumb4.gtf` for `concept1`, `Feisar\FE\thumb0.gtf` for `normal`; census: every model of every team carries one | 85 (the frame's two icons match thumb4 and thumb0) |
| selected column | `HD_Blue` once on the bare cell (`SelectedColumnCol` is not a key `HexSelection_ParseXml` reads); (149, 6, 20) with the art's alpha. Omega writes a grey, `0xff808080` | 90 |
| neighbour columns | the same cells ramping from `HexColFade` to `HexCol` toward the selected column (see "The honeycomb fades" below), every model's picture in black, ramped from `0x12000000` to `0x64000000` toward the selected column (locked rows too); on the selected column an open row's picture is white and a locked one's black at `0x64000000` | 90 (the ramp) |

Geometry, one settled RPCS3 frame (Feisar selected, fresh profile of the
maintainer's save): first column centre = the authored origin `x=272`, column
pitch 72 (fitted 72.2), row pitch 83 (fitted 82.8), half row 42, the columns of odd teams half a row lower (a team rule, not a window-slot rule: 24 rest grabs, `docs/ghidra/functions/ps3-hdfury-eu/team-selection-model.md`, "The banner and the hex column on a step"), hexagon 88x76. **70**:
one frame, in authored units through the page scale of "The layout scale"
below, which rests on one clean anchor (the stat blocks' 545-unit spacing).

**The columns are teams, the rows models**: `Right` from `concept1` lands on
the next team's `concept1` (2026-09-29 walk), so the centre column is the
selected team and its neighbours the teams either side (wrapping: chosen).
The cursor ring sits on the row of the chosen livery (a cell of the centre column
only, and it follows `Up`/`Down` between variants and `Left`/`Right` between teams).
Our picker offers three
liveries (`""`, `_c1`, `_n1`), each on the row its model occupies
(`Team::hex_cells`, `model_for_directory`).

**Superseded (2026-11-24, `shipselect-ring-wire`)**: the ring is one `Hexagon_HD_THICK_OUT.gtf` quad pulsing
with the widget's own clock, not six outline copies (`docs/ghidra/functions/ps3-hdfury-eu/ship-select-ring.md`);
the reading below is the history of the frame fit, whose 6 px band is that art's own thickness.

**The cursor ring (2026-11-19, `hd-ship-variant-outline`)**: play
reported that Ship Select did not highlight the selected variant. The ring was
drawn, but as the outline art alone: `Hexagon_HD_OUTLINE.gtf` is a ring 0.87
texel wide (alpha 221 on one texel, 128x64 art), about one pixel at 1920x1080,
in a red that vanished on the red cell. The Fury-style frame (`hd/menu-ship-select`)
reads a pale band 6 px wide inside the cell's edge (193/81/91 on the flats,
200/92/102 on the sides, perpendicular profile at the top and bottom edges: 602.5
to 608.5 and 670.5 to 676.5 of a 73 px cell), the cell's red unchanged inside it
(149/6/20). `Track Creation`'s frame has the same band (6 px, 223/169/174), so
the band is the widget class's, shared by `hex::draw_cells`; and `Omega`'s
Ship Select frame (`omega/menu-ship-select`) has a 4.6 px band, which is 6 px
times its grid's `Scale="0.8"`, in an opaque red (215/0/0) on a grey cell.
Drawn as the outline art repeated at one-unit insets (six copies, each twice,
the two-pass fill the selected column's red uses), the tint per screen: **chosen,
not measured**, because the XML authors no ring attribute (`HexSelection` reads
shape and colours only, and `Omega`'s carries the same `SelectedColumnCol`
`0x64ff0000` as HD's) and the executable's draw was not read (no Ghidra
instance was up). Whether the band is the art repeated or a stencilled hexagon is
unread; the frames fit either. The tint is HD's Fury-style pink by default and
`FrontEnd::team_hex_ring` where a title's differs (Omega: red, the HD style;
what HD's own HD style draws is unmeasured). Box metric (mean absolute difference
of the selected cell's box, `390,598,490,682` of the 1920x1080 pair): 0.0800 to
0.0459; `Track Creation`'s ring box (`450,440,570,545`): 0.1337 to 0.0985; mean
grey of the two pairs 4.55 to 4.51 and 7.89 to 7.83. Confidence 60 (one frame
each).

**Omega cross-check: ported, tint differs.** Omega's Ship Select draws the same
band through the same `draw_cells` (thickness scales with the grid's `Scale`, 4.6
px against the frame's 4.6) in its own red; its selected column's fill (grey in
the original, light red in ours) and the cell's thumbnail art are other open
differences. **`Cell Selection`'s outline is not this widget**: `CellMode`
authors its hexagons as `Bg_x_y`/`Outline_x_y` image layers, so its white
outline needs that screen's own reading (still open).

**The lock rule is inherited, labelled so**: a row is open when it is a model
this build lets a player race, padlocked otherwise - Pulse's law, unmeasured
on HD. HD keeps no unlock state (`gates_variants` is false), so the original's
fresh-profile frame opens exactly `concept1` and `normal` while this build
also opens `nitro` (its `_n1` variant races). A visible difference, kept so
the cursor never rests on a locked cell.

**The classic hulls' thumbnails are `DATA06`'s**: `DATA02` also ships
`thumb0..3`, a 256x64 top-down plan, and this build's mount order reaches it
first. The frame shows `DATA06`'s 126x64 three-quarter view, so the sheet
reads the **last** archive's copy of an `FE\thumb` name
(`hex::is_thumb`, `read_front_end_first`). Which rule the original uses is
unread; the later archive winning is the reading both frames agree with.

Pointer: each open hexagon is a target (`hex_contains`, so a click near an
edge picks the right cell); a click selects that team and livery and confirms
when it is already the chosen cell; a padlocked cell is nothing. This
replaces the old top/bottom half of the `NAVIGATE TEAM` bracket. Pad:
unchanged (left/right team, up/down livery). **Chosen**: the pad visits only
the offered rows; whether the original's cursor can rest on a locked row is
unmeasured. Tests: `picker::hd::tests::*` (the miniature) and
`hd_reads_its_own_team_selection` (the disc: the five colours, the origin,
Feisar's open rows and thumbnails, every model's thumbnail on the sheet).

### The honeycomb fades with the column's distance, and each cell is shaded across itself

The pair `hd/menu-ship-select` (Fury style, Feisar, Safe Area 96) shows the grey fill of the cells as a
function of the column, not one value, and each cell rising toward the selected column across itself
(cell centres 38.5 and 27.5 one and two columns out, 0.117 a pixel inside a cell). The law is the
widget's own: `_SetCell` ramps each quad from `HexColFade` to `HexCol` by column edge, over art whose
alpha is 221/255 (`docs/ghidra/functions/ps3-hdfury-eu/ship-select-ring.md`, "The cells", which has
the predicted against the measured values). It draws on every title that has this widget, Omega
included, and on both grids; there is no per-title fade data.

Measured on the pairs when the art, quad and ramp landed: `hd/menu-ship-select`'s hex column 5.21 to
3.18 mean grey and its centre column 8.59 to 4.00, the frame 2.73 to 2.54; `omega/menu-ship-select`
20.09 to 19.30. The padlock's own art and ramp and the silhouette behind it are drawn too
(`ship-select-ring.md`, "The cells": hex column 3.18 to 0.39, frame 2.54 to 2.24). What the same
frame still shows and is not drawn: the team card's fill at 31 where ours draws 50 (the authored
`HD_LightGrey` `0x7f646464` over black; the original's alpha reads about `0x50`; cause unread).

Tests: `picker::hd::tests::a_cell_fades_across_its_quad_toward_the_selected_column` (the ramp's
values and the quad), `selection_screens_ground_truth::hd_reads_its_own_team_selection` (the art's
alpha), `hd_ship_preview_ground_truth::the_honeycomb_fill_fades_toward_the_grids_edge` (the page
through the binary).

### Ship Select follows the variant, and draws what it adds in red, 2026-10-09 (hd-ship-variants)

A report from play: the livery row listed `HD`, `Fury Concept`,
`Fury Nitro`, but the craft stayed on the classic hull, and the stat bars were
plain on a Fury variant where the original paints the difference red.

**The preview follows the variant.** The picker's livery key was `None` on the
variant axis, so the hull never reloaded. It now keys on the variant id, reads
the hull from `variant_location` (the team's directory joined with the suffix by
the title's own `VariantJoin`: `Feisar` + `_c1` is `Data\Ships\Feisar_c1\ship.vex`,
`oag_game::preview::variant`), and a variant whose hull is not on the disc draws
the team's default and logs it (`model_or_default`; all 36 team directories exist, per a one-off census of the disc, and Feisar's three
hulls were loaded, so the fallback is for a missing hull rather than a known case). The headless `--menu-page ship-select` capture takes the same path
(`PreviewRequest::fallback`). Test:
`hd_ship_preview_ground_truth::each_variant_directory_has_a_hull_of_its_own`
(Feisar's three hulls are three different meshes). The skin axis (Pulse) is
untouched: the Pulse ship picker frame is byte-identical before and after
(`--menu-page ship-select` on `pulse-psp-eu`).

**The red, measured off an RPCS3 frame of a Fury variant** (`concept1`,
`data/reference/hd-capture/ship-variants/fury-concept-feisar.png`, Feisar,
1697x1058): the classic hull (`normal`) is the base. `SPEED` reads `080` against
the base `070` and `THRUST` `085` against `080`; `HANDLING` (`100`) and `SHIELD`
(`080`) equal the base and carry no red. The red span runs from the base rating's
end to the variant's (`0.70..0.80` and `0.80..0.85` of the block; on `SPEED` x 853..901 px
against a block spanning 517..995), the bar's two greys otherwise
unchanged, the nobble and the value at the variant's rating. Its inside colour is
`(172, 7, 23)` flat and opaque, which is `FEGlobals->HD_Blue` = `0xffac0717` (the
Fury palette, `DATA00`'s `skin.xml`) to the value, so the colour is read from the
data. **Which global the widget reaches for is a match on the value, not a read**:
`Team_Selection_Definition.xml` authors no colour for it (the five `Slide_N`
blocks author `HD_Grey` and `AlwaysSolidColor` only) and the widget class is
unread. Confidence 75: one frame, two bars that move, the other two that do not.

Drawn by `oag_ui_screens::picker::hd` (`TeamScreen::bonus`, `base_stats`,
`stat_bar`) through `oag_ui::menu::block::draw_span`, opaque and under the border.
The base is the livery row's entry with the empty id; a row without one (a skin
row, a team offering one hull) and a variant that rates lower than the base draw
no red (**chosen**, no frame shows a lower variant). Tests:
`picker::hd::tests::a_variants_added_rating_is_drawn_in_the_bonus_colour`,
`the_classic_hull_and_a_missing_colour_draw_no_red`,
`the_bonus_colour_is_the_fronts_hd_blue`.

Not done: the preview's pose (`hull_orbit`) is still the one fitted to the classic
Feisar frame, so the Fury hulls, which are shaped differently, sit a little off the
reference's framing (**chosen, not measured**). The `_n1` bars have no reference
frame. Omega: **ported, partly** (2026-10-13): `team_select` is wired on `oag-omega` and its `data09` copy of `Team_Selection_Definition.xml` is HD's dialect, but `team_variants` and `ship_preview_hull` are `None` there, so neither the variant preview nor the red has a model to draw on; `HD_Blue` exists in its `Fury_Colours` (`0xffac0717`). Hull directories of Omega's ships were not censused.

### The layout scale: the original is not drawn 1:1, 2026-10-08

Open question 12 of `hd-frontend.md` ("is the 1920x1080 space presented 1:1")
has an answer on this frame: **no**. One anchor that does not depend on this
build's drawing gives a uniform scale of **0.904** (picture units per
authored unit; confidence 60, one frame): the stat blocks' authored spacing
of 545 units reads 513 px, and their 60-unit row pitch reads 57 px, within a
pixel. The title rule spans the same `306..1811` px on all five pages walked,
so the transform is page-wide; the offset comes from the hex origin and the
block's left edge, which disagree by about 4 units. The offset is about `(+150, -8)` units. Our front end draws 1:1, so
every HD page is laid out about 1.1 times larger than the original's frame,
which is what the Ship Select sheet shows. **Not applied, and why:** HD's
Game Options carry `Screen Size` / `Safe Area Setting`, and the RPCS3 profile
the frame came from is the maintainer's save, so the scale may be that
setting rather than the default. A fresh-profile boot with the setting at its
default is the measurement that settles it; until then nothing here is
inset. **Superseded 2026-10-27**: on the 96 save the inset is centred, 0.96, and ours now draws it
(`docs/formats/hd-frontend.md`, "The front end is drawn inside the safe area"); the 0.904 and the (+150, -8)
offset above came from a single frame with an uncentred reading. Not the offset's origin either: a pure safe-area scale about the
centre would not move the centre, and this one does.

### The hex grid, 2026-10-08 (`hd-track-select`)

Measured off RPCS3 frame `030-track-settled0.png`
(Vineta K selected, 2000x1200), one frame:

- **Same geometry as `Team Selection`'s `HexSelection`** (72.2 x 82.8 units per
  column and row, odd columns half a row lower, hexagon 1.22 x its 72x62 art, the
  first column's centre on the authored origin `(210,500)`): column 0 reads at x 352
  px, which is `306 + (210-160) * 0.9424`, and the column step 68 px is 72.2 units.
  Confidence 70, one frame. So `picker::hd::hex::HexGrid` is the one grid type; the
  track screen's own `HexGrid` struct is gone and `draw_cells` is the one draw.
- **Nine columns, centre column selected**: a circuit per column, neighbours wrap
  round the twelve (Vineta K at the centre shows Tech De Ra to its left). Both
  rows of the selected column are red, the ring sits on the chosen direction's row.
  The two rows are the two directions (forward above, reverse below), as the
  2026-09-29 walk measured.
- **Colours**: the widget authors none, so its class defaults apply (`HexCol` `0x64808080`,
  `HexColFade` `0x32808080`), with `HD_Blue` on the selected column (Omega: a grey) and the same ramp as
  `Team Selection`'s over nine columns: 41, 35, 30 and 24 one to four columns out, as measured on one
  frame (`docs/ghidra/functions/ps3-hdfury-eu/ship-select-ring.md`, "The cells").
- **The picture in each hexagon** is the circuit's own white icon,
  `<environment>\FE\TrackSelectEmblem_BW.gtf` (the file `Cell Selection`'s `Track
  Emblem` draws, `cell_emblems::track_emblem_src`, shared rather than named twice).
  White on the selected column, black over the others, ramped from `0x12000000` to `0x64000000`
  toward it (`ship-select-ring.md`, "The cells"); a 50 unit quad over its 256 texels, the widget's own argument. The match of this file to
  the frame's pictures is by eye on one frame, not by a table.
- **Locks**: none. `Gate::read` returns `open()` for HD and the screen filters
  unoffered circuits before the grid exists, so no cell can be locked. Pulse's law,
  unmeasured on HD; nothing is drawn rather than a padlock on a guess.
- **The direction glyph** under the selected cell's icon is the widget's own (`ship-select-ring.md`,
  "The direction glyph"). On `hd/menu-track-select` the two centre cells go 14.22 to 0.23 mean grey, the
  glyph box 39.72 to 0.19, the grid region 3.68 to 1.13 and the frame 3.77 to 3.54. The glyph box's
  figure needs the still's clock to land on the frame the original's frame shows (its counter is not
  read at the grab); art, quad, place and turn do not.
- **Pointer**: each hexagon is a target (`What::Cell`, tested as a hexagon), a
  click steps to that circuit and direction and a second click confirms; the old
  top/bottom-half targets on the hex frame go when the grid exists. Pad unchanged.
- Omega: **checked, applies, not wired.** `omega-status.md` records no track picker
  for Omega (its racing starts from campaign events), and the `hd-cell-select` census
  found `TrackSelectEmblem_BW.gnf` per circuit there, so the icons exist; no
  `Track_Selection_Definition.xml` census was run on the PS4 data this lane, so
  whether a track screen is authored there is **open**.

### The circuit model, drawn 2026-10-09 (`hd-track-model`)

`fe/preview.bik` was never the model: each circuit ships a
`<environment>\fe\<scene>.vex` + `.rcsmodel` pair, and the executable names
all twelve. The **track-select record array** at `0x00924314` (stride `0x1c`,
`renderer.md`, confidence 88) holds the scene in field `+0x0c` and the
`.rcsmodel` in `+0x10`. Read off the ELF, in the record order (which is the
order the screen walks them in):

| Record | Environment folder | Scene file | Archive |
| ---: | --- | --- | --- |
| 0 | `01_Vineta_K` | `track01` | `DATA02` |
| 1 | `15_Anulpha_Pass` | `track08` | `DATA02` |
| 2 | `03_Track` | `track03` | `DATA02` |
| 3 | `04_Chenghou_Project` | `track04` | `DATA02` |
| 4 | `02_Track` | `track02` | `DATA02` |
| 5 | `10_Sebenco_Climb` | `track06` | `DATA02` |
| 6 | `05_Ubermall` | `track05` | `DATA02` |
| 7 | `12_Sol_2` | `track07` | `DATA02` |
| 8 | `Talons_Junction` | `talons_junction` | `DATA00` |
| 9 | `Amphiseum` | `Amphiseum` | `DATA00` |
| 10 | `Modesto_Heights` | `modesto` | `DATA00` |
| 11 | `Tech_De_Ra` | `tech_de_ra` | `DATA00` |

**All twelve are on the disc** (the earlier census filtered on `/fe/track` and
missed the four pack circuits' names). The table is `oag_hd::frontend`'s
`CIRCUIT_MODELS`, carried as `oag_title::FrontEnd::circuit_models`; a circuit
with no row draws nothing and the load log says so. `zone_1..4` carry a
`track01` pair on `DATA00` too, but no record names them, so Zone circuits draw
nothing here (whether Zone mode lists them on this screen is open).

**The material is `cf_fetracks.rcsmaterial`, not the fresnel blend.** Every
model's one material row is `cf_fetracks` over `fe_grad.gtf`; neither the
`.vex`, the `.rcsmodel` nor the executable names
`frontendconstantfranelblend.rcsmaterial`, which sits in the same folder
unreferenced (it is the Omega/2048 name too). The unfogged fragment variant
(`ps3-microcode.py fp-file`, block #2) normalises the two interpolators, dots
them, samples the one sampler at `(N.V, N.V)` and multiplies by the parameter
`0x81db67ea`; alpha is a literal and the model's state word (`0x006c`/`0x007c`)
says opaque. So a circuit is `ramp(N.V)`, **unlit**: surfaces facing the camera
take the ramp's dark end and grazing ones its bright end. `fe_grad.gtf` exists
twice for the eight base circuits: `DATA00`'s is grey (197 down to 104) and
`DATA02`'s blue-grey (177/198/222 down to 84/118/123); the mount order serves
`DATA00`'s, and RPCS3's frames are neutral grey (median 119/120/119 on Vineta
K, 130/128/129 on Moa Therma), which agrees. The four pack circuits' ramp is
grey on `DATA00` as well.

**Drawn** by `oag_game::preview::track_model`: the camera from the widget's
`OriginX=1308 OriginY=440 z=-180` (the centre of the `CIRCUIT MODEL` frame in
the 1920 by 1080 grid, so an absolute point as on the campaign flyer), the
vertical field of view 1.0 the flyer's own widget class measured, and the
ramp evaluated per vertex once a frame (the mesh shader's material word has no
free bit for a ramp-by-facing material). **Chosen, not measured**: that this
widget shares the flyer's field of view (checked against the frames, not fitted:
a 24 s sweep of this build, every 2 s, has its widest frame 739 grid units across
on Vineta K and 797 on Moa Therma, against 790 and 802 in `track-carousel`
frames 12 and 02, each of which is a lower bound on its circuit's widest yaw), the
pitch (0.55), the turntable's 24 s per revolution and its starting yaw (all three **now measured on HD**, see below), the
near and far planes, and the multiplier `0x81db67ea` (taken as 1: nothing in
the model or the executable gives its value). **Measured**: that the circuit turns (frames 12 and 24 of
`track-carousel` show Vineta K at different yaws); its rate and pose are below.

**The pose and the turntable, measured 2026-11-19 (`hd-track-select`)**: the `TrackModel` widget's `OriginX=1308 OriginY=440 z=-180` are
overwritten every frame by the screen's update, so the camera above holds only where a title's update is unread. On HD the update takes
the selected circuit's own `RotX`, `PosZ` and `PosY` from its `PI_Track` entry (Vineta K `0.35`, `-135`, `-20`; the origin is
`440 + PosY` down) and turns the circuit by one global angle stepped `0.01` rad a frame (`0.6` rad a second at 60 fps), backwards on a
reversed circuit, wrapped at `+-pi`, kept across visits (`docs/ghidra/functions/ps3-hdfury-eu/track-selection-screen.md`, "The circuit
model's update"). `oag_title::FrontEnd::circuit_turntable` carries the law (HD `Some`, Omega `None`), `oag_raceplay::catalogue::Track::model_pose`
the entry's numbers and `oag_game::preview::track_model::{Posing, Turntable}` the pose and the accumulator, ticked every frame by
`PickerStage::tick_turntable`. The chosen pitch (0.55), 24 s revolution and starting yaw stay for Omega only. Per-visit the table restarts at
zero in ours; the original keeps the angle across visits (open). The pair `hd/menu-track-select` (same original, ours before and after):
circuit-model frame (862,180)-(1747,675) mean absolute grey difference 22.5 to 13.1 raw, 17.7 to 8.6 with the page's warm mask, whole
frame `mean_grey` 9.98 to 7.89, rmse 0.120 to 0.099. **Omega ported: checked, applies, not wired** (`omega/menu-track-select` unchanged to the
digit, 19.10); Omega's `PI_Track` authors `RotX 0.45`, `PosX 0.55`, `PosY 0.175`, `PosZ -2.05` and `Scale 0.012`, in widget units whose update is unread.

**The backdrop behind both pickers is hidden on the pairs, 2026-11-19 (`hd-fury-backdrop`)**: the Fury cloud is a new roll on every boot,
so `hd/menu-track-select` and `hd/menu-ship-select` are photographed with its row tint written to zero in the original and drawn with
`--fury-tint 0` in ours; the pairs read 7.83 to 5.84 and 4.51 to 3.05 mean grey, and the page outside the model's frame 0.83 and 1.55 to
0.035 on both (`docs/ghidra/functions/ps3-hdfury-eu/menu-backdrop.md`, "Hidden for a compare shot"; `docs/tools/compare-page.md`). The
cloud a player sees is unchanged. Campaign Select, grid and cell are hidden the same way since `hd-fury-backdrop-2`, and ours states
the adapted luma the pair read (`--fury-adapted-luma`); numbers on that page. **Omega: checked, differs** (no Fury widget; its scene backdrop is another widget).

**Live, 2026-10-09** (Xvfb, software Vulkan, debug build): the model draws on
the real screen, the grey matches the capture's, and stepping the circuit
reloads it. The per-frame cost is the recolour (1 to 5 ms in a debug build for
45k to 152k vertices) and a whole-buffer upload of 4 to 14 MB; a colour-only
stream would cut the upload if it ever shows.

Pictures: `sheet1.png` (Vineta K, Metropia, Moa
Therma, Ubermall at 1 s and 4 s), against `track-carousel/02.png` (Moa
Therma) and `12.png`/`24.png` (Vineta K).

**Omega, ported** (`omega-track-model`, 2026-10-09). Omega authors the same screen and ships
the pairs under its own folder names (`02_metropia`, `03_moa_therma`), as 2048's `.rcsmodel`
over HD's geometry, with `FrontEndConstantFranelBlend` (a rim-lit fresnel term read off the PS4
shader, no ramp texture) in place of `cf_fetracks`, and a `TrackModel` widget that authors
`x`/`y`/`orthoScale`. Its table, the material, the widget and the open items are in
[omega-status.md](../formats/omega-status.md#the-circuit-model-on-track-select-2026-10-09-omega-track-model);
HD's own frames are byte-identical before and after.

### Walked live, 2026-09-29

Xvfb `:94`, debug build, `--autopilot --no-audio`, isolated
`XDG_CONFIG_HOME`, keyboard through `xdotool`: `Main Menu` -> `Campaign
Selection` -> `Grid Selection` -> `Cell Selection` -> Enter -> `SHIP SELECT`
(Feisar logo, `070 080 100 080`, footer `CONFIRM`/`BACK`). `Right` -> Qirex;
`Down` -> `Fury Concept` with Qirex `concept1`'s `085 080 085 090`. `Escape`
-> `Cell Selection`, same cell. `C` to `SKILLED`, Enter, `Escape` -> still
`TARGET (SKILLED)`. Mouse: a click on the team frame's right half -> the next
team, on the hex frame's top half -> the previous livery, on the ship frame
-> the race loads. Enter on `Fury Concept` flies `Data\Ships\Feisar_c1`.
`RACEBOX` -> START -> `SHIP SELECT` -> `Escape` -> the RACE page. Shots in
a scratch directory, not kept.

That walk found a real bug, fixed in the same change: the ship picker chose
its livery axis by whether the row's first id was empty, which HD's variant
table's classic-hull suffix also is, so `_c1`/`_n1` were written to
`race.skin` and the race flew the classic hull. It now keys on whether the
team declares skins.

## Wipeout HD/Fury: `Track Creation`, 2026-09-29

**The original shows a circuit screen on the RACEBOX path, and never on the
campaign path; this build reads it off the disc and walks it there.**

### Where it is shown, confidence 90

1. **Not on the campaign path.** `Cell Selection` redirects straight to
   `Team Selection`, and `TTY.log`'s cold-boot table
   (`docs/reverse-engineering/rpcs3-debugger.md`) reads `Cell Selection` ->
   `Team Selection` -> `Launch Game` with no circuit screen between. Confidence
   95, the same evidence the "Team Selection" section above rests on.
2. **On the RACEBOX path.** `racebox_definition.xml`'s `Single Player` screen
   redirects everything but `Tournament` to `goto="Track Creation"` (all five
   archives carrying the file agree; `hd-frontend.md`, confidence 94), and
   `scripts/rpcs3-drive.py browse --nav "Main Menu=right" --nav "Track
   Creation=right"` photographed the screen 27 times
   (`data/reference/hd-capture/track-carousel/`, `racebox/screen-Track-Creation.png`).
3. **Its own redirects.** `TrackRedirect`: `Main Menu->Mode == FE_ONLINE` goes to
   `CreateMPGame`; `Single Player->Mode == ai race` or `Ghost Viewer` goes to
   `Launch Game` (neither mode is enabled in `Single Player`'s mode list); every
   other case goes to `Team Selection`. `TrackRedirectBack` authors
   `forward="none"` and no `goto`: Back returns to the RACE page.
4. **Which file is live, and a correction.** `DATA00`'s served `skin.xml`
   includes `SrcRel="Track_Selection_Definition.xml"`, which only `DATA06`
   carries. **`racebox_definition.xml` does not author the screen** - it only
   names `Track Creation` as a `goto` target. The Ghidra page
   `docs/ghidra/functions/ps3-hdfury-eu/track-selection-screen.md` says the
   screen is in that file; it is not, and none of the five copies contains a
   `Track Creation` screen.

`Tournament C`, in the same file, is a separate screen (`TrackNumber0..11`,
`SelectedTrack0..11`, add/remove/randomise buttons) and is **not read**.

### `right` wraps at twelve, confidence 80; the rows are directions, confidence 90

**Measured**: the 27 frames of the `right`-only walk show Vineta K at press 0,
12 and 24, and every frame from 13 to 24 repeats the frame twelve earlier - the
highlight on the same top hex of the `TrackHexSelection` grid
(`columns="9" rows="2"`) and no `ReverseIcon`/`REVERSE` text in the circuit model
frame, where this build draws it for a reversed circuit. Names alone would not
tell a 24-entry list from a 12-wide wrap (the original never spells a direction
in a name), so the score rests on the cursor and the missing glyph, not on the
repeat.

**Measured 2026-09-29, confidence 90**: the grid's two rows are the two
directions. An RPCS3 walk pressing `right`, `down`, `right`, `down`, `up`,
`left` on `Track Creation`:
`Right` Anulpha Pass -> Moa Therma; `Down` on Anulpha Pass drew `REVERSE`
and the circular arrow icon with the lower hex highlighted, `Right` from
there stepped Moa Therma reversed (the same order), a second `Down` stayed
put, `Up` went back to forward with the icon gone, `Left` stepped back to
Anulpha Pass. The `CIRCUIT DIRECTION` hexes and the direction icon do the
work; the name never gains `REVERSE`. The earlier "24 entries, forward
then reverse" reading (`rpcs3-capture.md`) is therefore disproved, not just
no longer the one this build follows. The forward order is measured
(Vineta K, Anulpha Pass, Moa Therma, Chenghou Project, Metropia, Sebenco Climb,
Ubermall, Sol 2, Talon's Junction, The Amphiseum, Modesto Heights, Tech De Ra);
`Zone`'s four environments are not among them.

### What the file authors, and what is drawn

| Widget | Where (1920x1080) | Drawn here |
| --- | --- | --- |
| Title `RB_TRACK_SEL` | the skin's title position | yes |
| `MiniText` x3 (`CHOOSE CIRCUIT`, `CIRCUIT MODEL`, `CIRCUIT DIRECTION`) and `RACE INFORMATION` | (160,140) / (857,140) / (160,422) / (160,690) | yes |
| `EmblemOutline` images and fills | around (160,170) | yes |
| `Emblem` (no `src`) | (270,178) 192x192 | yes: `<environment>\FE\TrackSelectEmblem_Fury.gtf`, one per circuit on `DATA00` |
| `TrackName` (`idstring` a placeholder) | (500,370) centred | yes, the circuit's name |
| `Info1`/`Info2` `CIRCUIT LENGTH`/`RACE DISTANCE` | (880,680)/(880,705) | yes: `4.4KM` / `13.2KM` on Vineta K, length x the race's lap count |
| RECORDS heading, header row, 3x4 cells | from (160,744) | yes: `PERSONAL`/`FRIENDS`/`GLOBAL` and `---` |
| `ReverseIcon1..3` + `FE_REVERSE` text | (860,175) | yes, on a reverse circuit only (**chosen**: no frame has the cursor on the second row) |
| `Infinity` | (1080,705) | yes, where the race has no lap count |
| `Bracket` x3 | (160,170) 680x242 / (160,452) 680x230 / (856,170) 900x565 | yes (2026-10-27, `hd-select-chrome`): corner marks via `cell_brackets::draws`, plus the rects for layout and pointer. The `middle="true"` marks of Ship Select's frame stay open (art not found) |
| `FlyByMovie` (`preview.bik`, Bink) | **(500,190)** 260x170 (the widget's own `X`/`Y`; the `Item`'s (160,170) is not added) | yes (2026-11-19, `hd-track-flyby`): see "The fly-by, drawn" |
| `Model name="TrackModel"` | `OriginX=1308 OriginY=440 z=-180` | yes (2026-10-09, `hd-track-model`): the circuit's own scene, see "The circuit model, drawn" |
| `TrackHexSelection` | (210,500), 9x2 | yes (2026-10-08, `hd-track-select`): a circuit per column, forward and reverse rows - see "The hex grid" below |
| `Squares` page dots, `Padlock`, `Unlockcondition`, `furyship1..3` | - | no (`Squares` is an empty `<Item>` the XML comments as a dummy for the screen code to read; count, art and colours are in code, unread) |

The numbers above use the circuit's own spline for the length
(`oag_raceplay::circuit_length`, measured on a worker); the lap count is the
race's own setting (`oag_raceplay::catalogue::race_laps`), so the frame's `13.2KM`
is three laps and the number here follows the speed class. The PERSONAL, FRIENDS
and GLOBAL ids (`FE_PERSONAL`/`FE_FRIENDS`/`FE_GLOBAL`) are the string table's
own entries with that text, looked up through `DATA06`'s `entries.xml` where the
served table lacks them; the widgets author `string="16"`, a width, and the
original fills them from code. That id choice is **chosen, not measured**.

### Chosen, not measured

- **Axes**: measured, see "`right` wraps at twelve" above -
  left/right steps along a row, up/down switches direction.
  `oag_ui_screens::picker::Picker::with_rows`. **The order of the reverse row** is
  the forward order, also measured (one walk).
- **A reverse circuit is labelled with its forward twin's name**: the frame
  never spells a direction in the name.
- **Pointer**: the `CHOOSE CIRCUIT` frame's left/right halves step the circuit,
  the hex frame's top/bottom halves switch the direction row, the circuit model
  frame confirms, the secondary button backs out
  (`oag_ui_screens::picker::hd::track::targets`).
- **Confirm** opens `Team Selection` (the redirect's default), in Zone too since
  2026-10-26 (`oag_title::ZoneTeamStep::Offered`: the original's Zone `Team
  Selection` is unread on HD, so Pulse's rule, chosen, not measured; the screen
  previews the shared Zone ship and its model grid holds that one hull, with no
  thumbnail). **Back** reopens the RACE page; Back from
  `Team Selection` returns here on the same circuit and direction.
- **The three RACE page rows** (`TEAM`, `VARIANT`, `TRACK`) are dropped: both
  screens exist now, and HD's `Single Player` page carries none of them.

### Not drawn, and why

- **The circuit model** (`TrackModel`): drawn since 2026-10-09, see "The
  circuit model, drawn". Zone's circuits and any circuit outside the
  executable's twelve-row record draw nothing.
- **The fly-by** (`FlyByMovie`): drawn since 2026-11-19, see "The fly-by, drawn".
- **The hex grid** (`TrackHexSelection`): drawn since 2026-10-08, see below.
- **The page squares** (`Squares`, top right of the circuit model frame): empty
  container filled by code.
- **The RECORDS cells**: this build keeps no per-circuit record in the shape
  (name, team, time) the table wants, so every cell reads `---`.

### Walked live, 2026-09-29

Xvfb `:94`, debug build, `--autopilot --no-audio`, isolated `XDG_CONFIG_HOME`,
`xdotool`: `Main Menu` -> `RACEBOX` -> START -> `TRACK SELECT` on Vineta K;
`Right` -> Anulpha Pass (`5.1KM`); `Down` -> Vineta K reversed with the REVERSE
glyph; `Right` twice -> Moa Therma reversed; Enter -> `SHIP SELECT`; Escape ->
`TRACK SELECT` still on Moa Therma reversed; Enter, Enter -> the race loads
`Data\Environments\03_Track\track_reversed.vex`. Mouse: a click on the
frame's right half stepped, the left half stepped back, a right click
returned to the RACE page. Shots in a scratch directory, not kept.

## Wipeout HD/Fury and Omega: a hover lands on the hexagon drawn, 2026-09-30

`omega-frontend-fixes`. A player of Omega could not start a race from a
hexagon. Walked from the language picker under Xvfb: the keyboard path was fine
(`Return`, `Return` launches `grid0_3_1`; `Down`, `Return` launches `grid0_3_2`), and
the **mouse** failed. The hex sprites (`Hexagon_HD.mip`, `_OUTLINE`, `_THICK_OUT`) are
128x64 power-of-two textures whose opaque pixels are a 72x62 hexagon in the top-left
corner (alpha box x 1..72, y 1..62 on Omega's; `Hexlock_HD.mip`'s glyph is x 20..54).
[`oag_ui_screens::campaign::pointer`] tested the placed texture rectangle as if it were the
hexagon, so each hit region was a hexagon 128 wide and 111 tall centred 28 units right of
the art. Neighbours overlapped and the first target in cell order won: hovering
`grid0_3_2` (Speed Lap, unlocked) selected `grid0_2_2` (Time Trial, `Locked` unset), and a
confirm on a padlocked cell does nothing (the measured Pulse behaviour, kept).

The target is now the box of the sprite's opaque pixels (`Sheet::opaque_extent`: alpha at
half strength or more, **chosen, not measured**), built by `oag_game::campaign::hit`, which
the live session and the test both call.
`crates/game/tests/campaign_pointer_ground_truth.rs` probes the centre and six points at
0.7 of the circumradius of every occupied hex of every grid on Omega and on HD/Fury and
requires each to land on its own cell; it fails on the old targets on both. The same probes
run on `pulse-psp-eu` (480x272 grid) and pass with the old targets and the new ones, so Pulse
was not broken and is not changed in practice.

Two smaller mouse dead ends on the same screens, fixed together:

- **Omega's `Grid Selection` has no flyer card**, so the click target that used to fall
  back to `Flyer Pad Lock`'s authored rect (`x=934 y=304 512x512`, the padlock that sits on
  a card) was an invisible square. With no card drawn a click anywhere in the page's content
  band (`hd::CONFIRM_BAND`, between the header and footer rules) confirms the one tier on
  screen; the arrows still win where they overlap. Chosen, not measured.
- **A cell the engine cannot race says so.** `NitroBattle` and `Detonator` (25 of Omega's
  167 cells) refused the launch with only a log line. `Cell Selection` now shows
  `OAG_CAMPAIGN_MODE_UNSUPPORTED` (or `OAG_CAMPAIGN_TRACK_UNAVAILABLE` for a circuit the
  disc lacks) a row above the footer, in the legend's own word face
  (`NavigationLegend::notice`), until the next input. The wording and the row are ours. A
  locked cell still shows nothing beyond its padlock.

## Omega: `Campaign Selection`, 2026-11-05 (`omega-chooser`)

`--menu-page campaign-select` draws on Omega, and RACE CAMPAIGN opens it. **One reader serves HD and Omega**: the screen's
`campaignList`, `<Redirect>` and the target screens' `flyerlist` are read off the XML by `oag_ui_screens::campaign::selection::Chooser::read`
(no title is named; `Campaign` is an index into the list), where the chooser used to be an `enum { Fury, Hd }` over `oag_hd` constants.
`Screens::collect` still has no `<MiniText>` or conditional-`<Redirect>` arm; both are read off the raw tree for this one screen.

| what | Omega's `CellMode_Definition.xml` (`data09`, 69,457 bytes) | HD's `DATA06` copy | confidence |
| --- | --- | --- | --- |
| `campaignList` | `FE_RC` (2048), `FE_RC_HD`, `FE_RC_FURY`: **2048 first, the default** (the frame shows its card selected) | `FE_RC_FURY`, `FE_RC_HD` | 90 |
| redirect | `FE_RC` -> `Grid Selection 2048`, `FE_RC_HD` -> `Grid Selection`, `FE_RC_FURY` -> `Grid Selection Fury`; `<Default goto="To Be Done">` | the same two, no 2048 row | 90 |
| `flyerlist` of each target | `grid16`..`grid18`, `grid0`..`grid7`, `grid8`..`grid15` | `grid0`..`grid7`, `grid8`..`grid15` | 95 |
| medal and rank labels | HD counter `(1075, 710)`, Fury `(1395, 710)`, `RankItem` block (`CO_RANK` at `(885, 710)`, shield `Rank_Icon_Endrace.gtf` at `(905, 725)`) | HD `(1395, 710)`, Fury `(755, 710)` | 90 |
| `<Flyer>` widgets | `2048CampaignFlyerModel` `x -0.55`, `RotY 1.3`, pivot `-0.7`; `HD...` `x -0.2`, `RotY 0`, pivot `0`; `Fury...` `x 0.2`, `RotY -1.3`, pivot `0.7`; all `OriginX 960`, `z -2.0`, `orthoScaleX 0.01443748`, `Y`/`Z` `0.01968749` | `OriginX 640`/`1280`, `z -70`, `orthoScale 0.75` | 95 |

**The cards stand where the screen's setup puts them, not where the widgets do** (2026-12-30): a place and a turn per card for each of
the three selections, read off the executable ([campaign-selection.md](../ghidra/functions/ps4-omega-eu/campaign-selection.md); confidence 88) and held
in `oag_omega::selection_cards`. A swing moves a card as well as turning it, at HD's `|delta| * 5` rate. HD's cards are unchanged: its setup writes the
widgets' own numbers. `SelectionCards::zoom`, 1 over the 90 % safe area, is **chosen, not measured**: it puts the chosen card at the height of the frame's; ours is
about 3 % narrower. The pair frame is the only original frame of this screen (2048 selected), so the other two states are the table's alone.

What draws, and what is chosen or missing (`omega/menu-campaign-select` pair, below): the title, the `CAMPAIGN MODES` subtitle and the `RANK` label as
the pickers' `MiniText` headings (a square bullet and small text; HD's `GOLD MEDALS` label draws the same way now), the rank block when 2048 is selected
(`RANK`, the shield, the number `0` and an empty experience bar: the rank is the player's, authored `99` is a placeholder, and a fresh profile has none; **chosen**),
only the selected campaign's counter, the three cards, and the footer. The three `Caption*` widgets author Chinese strings (`反重力赛车2048`) and the frame draws none, so a
literal the face cannot spell is not drawn (**chosen**, read off that frame; a Chinese-language profile, whose face has the glyphs, would draw them).
**Fixed 2026-11-12 (`omega-campaign-card-art`): the 2048 card's art.** The banner, the `2048` wordmark and the roundel drew as striped hexagons, bare lettering boxes and a plain disc because the card's
textures were sampled at rest. Every texture resolved and decoded all along (the card's ten `.gnf` slots, `2048_backing_scroll`, `2048_circle_scroll`, `2048_agrc_logo_text`, `2048_agrc_ship`, `2048_game_lines` among them); what was missing was the
**UV keys**, which Omega's exporter writes into each `Mesh` node of the card's `.vex`, not into a material curve (`docs/ghidra/functions/ps4-omega-eu/billboards.md`, "The UV keys"): the card went through
`psp2::build_with_vex`, which does not read them, where billboards go through `psp2::build_billboard`. The navy banner is `2048_backing_scroll.gnf` (blended on its alpha, scrolled): at rest its V range 0.19 to 0.41 is the texture's transparent half, so only the hatching (`2048_game_lines`) behind it
showed. The keys at the card's settled moment (`flyer::SETTLED_SECONDS`) put it on the navy half; the roundel's ring and fan (`2048_circle_scroll`) and lettering (`2048_agrc_logo_text`) come in with the same keys. `oag_game::flyer::CardSpec::keyed` turns the keys on, and `Campaign Selection`'s three cards set it
(`oag_game::campaign`); `psp2_scene::model_named` takes it as a parameter. **The HD and Fury cards are keyed too, and their teal and red ring logos now draw** where the original's frame has them. Census (PS4 `Data/FE/Flyers`, `build_billboard` against `build_with_vex`): every PS4 flyer front authors UV keys (`01_uplift`..`09_Blitzed` two tracks, `10_Impact` 8, `11_Voltage` 11, `12_Turbulance` 3, `13_Vortex` 2, `14_Corruption` 3,
`15_Nuked` 6, `16_Aftermath` 13; `2048_campaign` 4, `hd_campaign` 3, `fury_campaign` 2), every back one or two. **The grid cards are left unkeyed, on purpose**: the one original frame of a grid card is `omega/menu-grid-select` (`09_Blitzed`), which keyed and unkeyed draw pixel for pixel alike; the others change (`16_Aftermath` gains white shards across its panel, `11_Voltage` a light strip, `10_Impact` a patch of its panel) with no original frame to say which is right, so they stay as built until one is captured (open: pair a later grid and flip `CardSpec::keyed` for the grid cards).
Pinned by `omega_campaign_screens_ground_truth::omegas_campaign_carries_fury_s_layout_and_every_card` (the banner's UVs, through the keys at the settled moment, all land on opaque texels; unkeyed none do) and `the_campaign_select_frame_shows_the_2048_banner` (the frame's banner box is 78 per cent navy through the real binary; 0 with `keyed` off on the campaign cards). Mean grey against `omega/menu-campaign-select` (`theirs.png`, ours rendered at this tree's `quick` build with the pair's flags; whole frame RMSE 0.386 to 0.350, mean grey 56.3 to 46.2): 2048 card box (x 192-997, y 195-905) RMSE 0.413 to 0.275, mean grey 69.3 to 32.3; banner (x 195-1000, y 265-515) 0.546 to 0.286, 119.2 to 31.4; roundel (x 290-650, y 455-800) 0.561 to 0.437, 112.8 to 71.7 (what is left is the card standing about 26 px left of the frame's and the roundel's ring a little small); HD and Fury box (x 1000-1520, y 200-1080) 72.1 to 72.5, unchanged, because its error is the open pose below, though the cards now carry their logos.
**HD** (checked, applies, unchanged): HD's own `campaign-select` goes through the PS3 `.rcsmodel` path (`psp2::is_psp2` is false), which `keyed` never reaches; rendered with `keyed` on and off, the frames are identical.
**Open, named:** (1) ~~the `2048_campaign` card's art draws wrong~~ (done, above); (2) ~~the unselected cards stand left of the frame's~~ (done, the setup's table above); (3) **2048 does not open a grid**: `grid_16`..`grid_18` are three `PI_Grid` stubs
(`Campaign="2048"`, `FlyerName="flyer2048"`, no `RequiredPoints`, no cells), the grid reader skips them (`omega_campaign_launch_ground_truth`: sixteen of nineteen parse), and
`Grid Selection 2048` redirects to `Cell Selection 2048`, whose events are `Campaign2048_Definition.xml`'s `FE3DCanvas`/`CanvasLabel` map, unread. Confirming the 2048 entry
leaves the chooser and shows `OAG_CAMPAIGN_NOT_PLAYABLE` above the footer (ours; English and two machine translations, French lags) instead of drawing HD's
cell screen with nothing in it. HD and Fury each open their own grid (`grid0`, `grid8`), Back returns to the entry (`campaign_cursor_ground_truth::omegas_chooser_opens_hd_and_fury_and_keeps_2048_on_the_chooser`).
Measured: `omega/menu-campaign-select` (the original frame kept as `gap-campaign-select`, ours at the same size), mean grey distance 52.7 over the whole frame, 78.4 over the chooser's bracket (x 160-1755, y 170-950), 61.6 over its left 880 px and 99.1 over the right 715 (where HD and Fury stand); both images read. Lineage: **checked, applies** to HD (the same reader serves its `DATA06` chooser; `hd_flyer_ground_truth`, the HD pair
and the old tests hold); 2048 Vita has no `CellMode_Definition.xml` (**checked, differs**).

## HD and Omega `Grid Selection` on a touch screen, 2026-11-05

A touch player could not leave the first grid: the pager's only pointer routes were the wheel and
two arrow rects, and a finger's drag (`Pointer::drag`) was ignored.

- **A vertical swipe steps between grids.** `GridSelection::hd_pointer` feeds each tick's drag to
  a per-gesture `hd::Swipe`: swipe up is the next grid, swipe down the previous one, through the
  same wrapping `step` the wheel and the pad call. It steps **once per gesture** however far the
  finger goes, only when it travelled further along the page than across it, and forgets the
  gesture at the lift (the lift tick carries the last of the drag). A page with one grid ignores it.
  Direction and `hd::SWIPE_STEP_TRAVEL` (120 units of the screen's 1920x1080 grid, a ninth of the
  page's height) are **chosen, not measured**: the original is played on a pad.
- **A swipe never confirms the card.** `oag_game::pointer::Window` reports a finger past its tap
  threshold as a drag with no position and no click, and the lift is `released` alone; a tap on
  the card still confirms. Pinned by `oag_ui_screens::campaign::hd::tests` (`a_swipe_*`,
  `one_long_swipe_steps_once_and_only_once`, `the_next_gesture_steps_again`, `a_tap_on_the_card_still_confirms`).
- **Omega takes the same path.** `CampaignStage::is_hd` (`oag_game`'s `app/campaign_stage.rs`) is `CampaignDialect::draws_hd_screens`, true for
  HD and Omega, and `campaign_pointer` hands both to `hd_pointer`: one change, no title branching.
  Checked on the PS4 package: its `Grid Selection` authors the same two arrows at the same rects.

**Why the arrows never served a touch player**, read off `hdfury-ps3-eu-dec.iso` and the PS4
package (`CellMode_Definition.xml`):

- `Flyer Left Arrow` is `x=710 y=540 32x64` and `Flyer Right Arrow` `x=1700 y=540 96x64`
  (`src=Data\FE\Images\tilted_arrows.gtf`), and `hd_grid_targets` makes a target of each from
  those authored sizes.
- **The rects are fingertip-hostile**: 32x64 units of a 1080-unit-tall page is about 21x43 px (one scale, 2/3) on a
  1280x800 screen. Neither overlaps the card (the card spans roughly x=770 to 1610 on HD), so the
  card does not shadow them.

### The flyer arrows draw and can be tapped (2026-11-06, `hd-grid-arrows`)

- **Drawn**: `tilted_arrows.gtf` is in `OTHER_TEXTURES` (HD) and the loader's `.gtf` to `.gnf` sibling fallback reads Omega's
  copy. The texture is one white 128x63 sheet with alpha; the left arrow is `U=0`, `TxtrWidth=32`, the right `U=32`,
  `TxtrWidth=96`, so the colour is all tint.
- **The colour is code, not data**: `FlyerSelection`'s per-frame update gives each arrow `0x646464` with alpha `0xFF`, or
  `0x7F` when there is no page to go to (the left arrow on the first card, the right on the last); the authored
  `Color="0xFF8AC0CA"` never reaches the screen. `oag_ui_screens::campaign::hd::flyer_arrow_color`, evidence and
  addresses in `docs/ghidra/functions/ps3-hdfury-eu/flyer-selection-arrows.md`. Confidence 90. The earlier fitted constant
  (`100,100,100` for both arrows) is gone.
- **Against the frames** (`menu-grid-select`, the pair re-rendered with its recorded flags and 96 % Safe Area): HD's right
  arrow box differs from the original's by 0.01 grey (3,079 px of arrow, the same count in both); the left arrow adds `50`
  over the dark backdrop in both, but the original's sits under the flyer's particle glow, so its box (52.9 mean grey
  difference) is the card art's error, not the arrow's. Omega's left arrow box goes from 25.5 to 11.3 and its right is
  6.1; both are backdrop (the original's is 243 grey where ours is 255) and the open blend question on the ghidra page.
- **Tap rect**: each arrow's tap rect is its drawn rect grown by `hd::ARROW_TAP_MARGIN` (64 units, 43 px at 2/3 scale) on every
  side, so about 160x192 (left) and 224x192 units (right), and cut back at the card's own edge so a tap on the card still
  confirms it. **Chosen, not measured**: the original is played on a pad and its click region is not read. With no card
  drawn (Omega) the arrows still come first in the target list and win over the page-wide confirm band. Pinned by
  `a_tap_beside_a_drawn_arrow_pages_the_grid`, `a_tap_on_the_card_still_confirms_it_beside_a_grown_arrow`,
  `with_no_card_drawn_a_tap_beside_an_arrow_pages_rather_than_confirms`, and the swipe tests stay as they were.
  `hd_pointer` has no hover path to preserve; the wheel and the swipe are untouched.
- **Open**: the original dims an arrow with nothing to page to, which suggests its pad does not wrap at the ends of a range;
  `GridSelection::step` wraps (chosen) and a dimmed arrow here still pages. Not changed.
- **Omega**: ported (same arrow code in `FUN_01546a50`, three ranges where HD has two); frame blend differs, see the ghidra page.

- `step` wraps and returns `Moved` even with one grid (the wheel and the arrows share this); the
  swipe checks the count itself.

## Wipeout HD PSN: the campaign with no chooser, 2026-10-07

Wipeout HD's PSN download (`NPEA00057` v3.00, no Fury) carries no `DATA06`, so it
has no `Campaign Selection` and no `Grid Selection Fury`: RACE CAMPAIGN opens
`Grid Selection` over its eight grids directly. Measured on RPCS3 (main menu,
`EVENT 01/08`, `CHOOSE RACE`), and the same screen, grids and cell layout as the
disc's HD branch: the package's `data02` screen file and grids are the disc's
`DATA02` ones byte for byte, and its `data04` grids are `DATA06`'s HD grids bar the
`Campaign="HD"` attribute. The wiring is `oag_title::Campaign::screen_archive`
(`Some(DATA06)` on the disc, `None` on PSN) and `load_hd` skipping the selection
pair when it is absent; no new reader. Evidence, frames and the art differences
from RPCS3's `Cell Selection` are in `docs/formats/hd-psn.md`, "The campaign".
Lineage check (2048 / Omega): **checked, differs** - Omega's front end is HD's
`PI001` plugin carried forward and reads its screens through its
own `load_omega` branch off `data09`, which `screen_archive` does not touch; 2048 has no `CellMode_Definition.xml`.

## Wipeout HD/Fury: what still differs from the original, ranked - measured 2026-10-08

Matched pairs of every page a player passes on the way to a race: the
original on RPCS3 (`BCES-00664`, 2000x1200 virtual display, frame cropped
`2000x1125+0+37`, a 24-frame burst across each transition and settled frames
after) against this build, walked live under software Vulkan (Xvfb,
`--no-audio`, a fresh profile; about 5 fps, so bursts of ours are slow motion
and **no geometry is read off the live crops**) and as `--menu-page` stills
at 1280x720. Sheets (original above, ours below) are under
`page-*.png`, raw frames under `ref/` and
`ours-live/` there. Sightings: Main Menu, Ship Select and Racebox setup on two
boots (this lane and `hd-capture/*`), Campaign Selection and Grid on this
boot plus the `hd-flyer` lane's; Cell Selection once. **Confounds, not
gaps:** the RPCS3 profile carries the maintainer's save (default team
Feisar against our Assegai, first circuit Vineta K against our Anulpha Pass,
unlock state), and the walk reached no Tournament cell (not reached; the grids
hold 24 `Tournament` cells in the archive read, none walked).

1. **Ship Select has no craft, no team hex column.** The original draws the
   team's hull static in the `SHIP MODEL` frame (no turntable: five seconds
   apart the pose is identical, so Pulse's 12 s `orbit_for` does not apply),
   a column of seven team hexes with padlocks and hull icons, and corner
   brackets. Ours draws the empty frame and the livery name as text.
   Sheets: `page-ship-select.png`, `page-ship-select-still.png`. The pose is
   authored (`ShipModel`, `OriginX=1220 OriginY=412 z=-24 RotX=0.4 RotY=-0.5`).
   Omega: checked, applies (draws an empty frame too), not wired.
   **Fixed 2026-10-08 (hd-fe-look): the craft draws** - the team's race hull
   (`Data\Ships\<team>\ship.vex` + `.rcsmodel`, livery as the race paints it; since 2026-10-09 the selected variant's own directory)
   at a fixed pose, `FrontEnd::ship_preview_hull` Title data (`Some("ship.vex")`
   on HD only). Two things found: HD's hull has one stray vertex hundreds of
   units out (bound 257 against a hull some 13 long), so the viewer's
   bounding-sphere framing drew a speck - `preview::frame_hull` frames from the
   1st-99th percentile box instead; and the pose (`hull_orbit`: yaw 5.9, pitch
   0.5, zoom 0.6) is **chosen, not measured**, fitted by eye to the original's
   Feisar frame (different team, so shape differs). The authored `ShipModel`
   `RotX`/`RotY` are not composed yet. Sheet: `page-ship-select-after.png`.
   Still missing on this screen: the brackets, the loyalty value, and the
   original's default team (save-state confound).
   **2026-10-10 (hd-ship-select-anim): the swap is measured and drawn** - the
   craft is absent for the first 0.9 s, a step cuts it for 60 ms and eases it
   in over 0.45 s, no turntable; see `selection-screens.md`, "The craft's swap
   on HD/Fury". Still open: the per-team pose and framing, the step's particle
   burst.
   **Fixed 2026-10-08 (hd-ship-select): the team hex column draws** - see
   "The `NAVIGATE TEAM` honeycomb" below. Omega: checked, applies (same
   `Team_Selection_Definition.xml` in `data09.psarc`, which `crates/omega`
   skips), not wired; its thumbnails and `Padlock.gtf` were not censused.
2. **Cell Selection lacks the card.** The original lays the grid's red flyer
   (the event logo "blitzed", the striped rail, a black hex field of about 30
   cells with the event's hexes lit), an event-type icon beside each of
   Event Type / Track / Speed Class / Weapons, the next grid's logo under
   "12 MORE POINTS NEEDED TO UNLOCK", and bold upper-case values
   (`SINGLE RACE`, `VENOM`). Ours draws six hexes, no card, no icons, values
   in mixed case. Needs the flyer's face-on pose (the open "swing" in the
   `hd-flyer` thread). Cell-to-cell d-pad moves land on the same cells on both
   sides (`sheets/cell-nav.png`). Omega: same screen, same gap.
   **Fixed 2026-10-08 (hd-cell-select): the card, the hex field, the four icons,
   the brackets, the next-grid logo and the capitalised values draw** - see
   "`Cell Selection`'s card, field, icons and brackets" below.
3. **Frame chrome on the campaign pages.** The original carries the
   `SCREEN TITLE` caption, a bold title with the arrow, a rule above the page
   and a `NAVIGATION` line (d-pad glyphs) in the footer on every page. Ours
   has no top rule on Campaign Select and Grid, no caption, no NAVIGATION
   entry, and a title at another size and offset. Ours shows keyboard glyphs
   (auto style on a keyboard-driven run, not a gap).
   **Fixed 2026-10-08 (hd-cell-select)**: the rules and the title's bullet were
   being drawn and then lost (a shared quad buffer, below), the title is now the
   original's 150 grey, the `SCREEN TITLE` caption and the `NAVIGATION` entry
   draw. Not fixed: the title's size and offset against the 0.904 layout scale.
4. **No page transitions.** On entering Campaign Select the original scrambles
   the title, slides the two flyers in and flies the particle scene through
   (`trans-campsel-original.png`); ours cuts. `--menu-anim-phase 0.3` draws a
   byte-identical image to the settled one (compared, 0 differing pixels), so
   no tween exists on these pages.
5. **Main Menu is our own tree.** Original: `MAIN MENU` with CAMPAIGN,
   RACEBOX, ONLINE, OPTIONS, RECORDS tabs plus a `GAME GUIDE INFO` feed;
   ours: `OPENANTIGRAV` with RACE CAMPAIGN, RACEBOX, REMIX, RECORDS, OPTIONS,
   QUIT (`page-main-menu-still.png`). Chosen by the project's menu tree, not
   a bug in HD's wiring.
6. **Racebox setup page.** Original: `RACEBOX`, rows RACE TYPE / SPEED CLASS /
   WEAPONS / AI DIFFICULTY / NUMBER OF PLAYERS / SPLIT SCREEN / TARGET / ZONE
   TARGET and a menu-icon panel; ours: `RACE` with MODE / SPEED CLASS / AI
   DIFFICULTY / START / BACK (`page-racebox-setup.png`).
7. **Track Select.** *(hex grid landed 2026-10-08, `hd-track-select`; the
   shaded circuit model landed 2026-10-09, `hd-track-model`.)* Layout and
   records table match; the moving fly-by
   picture landed 2026-11-19 (`hd-track-flyby`; it moves: 17 % of the window's pixels differ across 1.5 s). Ours
   also draws the hex window's stills as nothing (`no slideshow chain`). **The hex grid's slide, half-row phase, ring ease and
   ring clock landed 2026-11-25 (`hd-front-end-ranked`)**: `TrackHexSelection_Update` runs `HexSelection`'s step and update in
   one frame (a sixth of a pitch on the step frame, snap on the fifth), steps at most once per 0.2 s, keeps its half-row phase
   by the circuit's index, eases the ring half way to the other direction's row each frame, and pulses the ring on a counter that
   is never reset between visits (`docs/ghidra/functions/ps3-hdfury-eu/ship-select-ring.md`, "Track Select"). The pair
   `hd/menu-track-select`: the ring's band 27.4 to 2.9 mean grey, the ring box 19.7 to 14.3, the grid region 3.99 to 3.68
   (twin capture 3.98 to 3.67). The 0.2 s input cooldown, the `>>>` glyph and the `Faded` cell art are
   wired.
8. **Loading, EndRace.** Not re-paired: ours on software Vulkan sat on Ship
   Select for 32 s without reaching a load. See the `hd-loading-screen` and
   `lane-hd-endrace` captures.

Not a gap (checked): what looked like an `ELIMINATOR` against `NitroBattle`
mismatch on The Amphiseum was two different cells (`grid8_3_2` Elimination,
`grid8_2_1` NitroBattle) reached by dropped presses, not a label bug.

### Fury page content against the original, masked scorer (2026-11-05, `fury-menu-content`)

`scripts/fury-menu-masked-score.py` scores a Fury menu pair with the animated backdrop excluded, because
`theirs.png` carries RPCS3's 16-bit QUADS wrap (`docs/reverse-engineering/rpcs3-index-wrap.md`) and the
backdrop there is wrong. Mask: warm pixels (`R - B >= 8`, `G >= 0.30 R`, `R >= 20`) of either frame, dilated
5 px, frozen from the before pairs (`--freeze`) and reused for the after (`--mask`); covers 9.8 % (track), 13.3 % (ship),
10.4 % (grid) of the frame; the circuit thumbnail's rectangle is never masked. Mean grey difference, before to after:

| pair | whole frame | masked |
| --- | --- | --- |
| `hd/menu-track-select` | 12.67 to 10.49 | 10.61 to 8.20 (-22.7 %) |
| `hd/menu-ship-select` | 11.04 to 11.04 | 5.28 to 5.28 |
| `hd/menu-grid-select` | 8.47 to 7.92 | 4.08 to 3.47 (-14.9 %) |

Re-rendering unchanged code reproduces every number to the last digit, so the floor is zero.

- **Grid Selection**: `EventNum` goes through `cell_text::draw` (capitals, bold `Title` face, 150 grey, as Cell Selection
  already does); `unlockboxbrackets`' `dot.gtf` fill and its `<Bracket>` corner marks draw (the panel round `12 MORE POINTS`);
  `Flyer Left/Right Arrow` draw (`tilted_arrows.gtf` joined `oag_hd::campaign::OTHER_TEXTURES`, `dot.gtf` too) in
  `100,100,100` where the screen authors `0xFF8AC0CA` (the recolouring is `FlyerSelection`'s own update, read since:
  "The flyer arrows draw and can be tapped").
- **Track Select records rows**: the rows author `color=HD_LightGrey` (resolved `0x7f646464`) and `textcolor=HD_Grey`.
  The block fill dropped the colour's own alpha, and the label was always white. `oag_ui::menu::block::draw_fill` now
  multiplies the colour's alpha into each pass and `BlockWidget::text_color` carries `TextColor`. Fill reads 38 where the
  frame reads 26: **open**, one pass or one factor is still unread.
- **Phase, not content**: the grid card art sweeps 2.54 to 3.47 masked over `SETTLED_SECONDS` 0.5..5.5 (period 4 s), so most of
  the card's remaining error is which moment of its loop the capture caught. The circuit model is a turntable
  (`TURN_SECONDS`, `YAW0`), same reading. Neither was tuned to one frame.
- **Needs RE, not done**: Ship Select's hull (the lens 0.41, pitch 0.22, slide are fitted over the authored `RotX=0.4`; the
  rotation convention is unread), the page `Squares` (an empty `<Item>`, count, art and colours in code), the NAVIGATION footer's glyph spacing on Grid Selection (ours 50 px wider between
  entries), the ship hex column's lock states (the frame is a profile with Feisar and one more unlocked; ours unlocks
  more, and `unlock_everything = false` changed no pixel).
- **Omega** (HD's front end): **ported**, same code path. `omega/menu-grid-select` 16.54 to 15.82, `omega/menu-track-select`
  19.30 to 19.10 mean grey, the other Omega menu pairs and `hd/menu-campaign-select`, `menu-cell-select` unchanged
  to the digit (sibling `.gnf` for the new textures came through `gnf_sibling`).

### `Cell Selection`'s card, field, icons and brackets (2026-10-08, hd-cell-select)

Measured against `088-cell-settled1.png`
(RPCS3, the first cell of `09_blitzed`, a fresh zero-medal profile) and drawn
with `--menu-page cell-select` on the same grid; sheets under
a scratch directory, not kept (`before.png`, `a5.png`, `b3.png`).

**The red card is the grid's flyer seen from behind.** `Cell Selection` authors
no `<Flyer>` of its own (the top-level `FlyerModel` is shared), and
`CampaignStage::flyer_shows` returned nothing for the screen - that is why no
card drew. The picture is `Data\FE\Flyers\<grid>\flyer_Back.vex` (`bgplane`,
`stripes`, the wordmark layer; textures `flyer_back_colour.gtf`, `scroll_col.gtf`,
`<grid>_elements.gtf`), through the same path as the front card
(`oag_game::flyer`, `Side::Back`). Its camera aspect is 1.5389 like the front's
(`+0x20` = `0x4a2c`, the Fury window).

- **Rectangle, measured; pose derived.** The frame puts the card on authored
  columns 165 to 1756 and rows 139 to 937 (centred, 1.994 wide for its height; the
  page's rule `GridTopBar` inside it spans 190 to 1690). Reading it through the
  frame's own mapping (`px = 157 + 0.94 * x`, from `GridTopBar`'s two ends) rather
  than guessing the layout scale. A card `CARD_HEIGHT` tall at `FOV_Y` fills 798 of
  1080 rows at 82.5 units, face-on: `CELL_POSE`, no fitted number. The width needs
  `BACK_STRETCH` 1.2965 (= 1.994 / 1.5389), **chosen, not measured**: the stretch
  scales the card and its picture together. `BACK_WINDOW` 0.321 is the Fury
  window, chosen.
- **The outline is the front's, mirrored.** `00_flyer.vex`'s `cardShape` (chamfer
  top-left, notches) cut the back at its chamfer top-right with the notches on the
  other edge, as the frame shows; no reflection under it.
- **Superseded 2026-11-18 (`hd-menu-cell`): the gain is the front end's bloom chain.** The original draws a card
  into the scene `FunkLayer`'s chain reads, so its level is the adapted exposure plus the bloom, which follow the
  page (read live: 2.5 on this card, 2.2 to 3.3 on Fury's grid cards, the floor of 1 on the base campaign's and
  on `Campaign Selection`). The frame this bullet measured is of 2026-10-08, before the capture profile wrote
  RPCS3's colour buffers back (`docs/reverse-engineering/rpcs3-capture.md`), and read 130; on the compare profile
  the back panel reads 103. On the Fury style the card is now drawn into the
  backdrop's chain and `FURY_GAIN` stays only as the stand-in where no chain runs
  (`docs/ghidra/functions/ps3-hdfury-eu/front-end-model-lighting.md`, "The flyer card is drawn before the
  resolve"). The bullet as written:
- **Fury's cards are drawn at twice their texel colour: `FURY_GAIN` 2.0,
  measured, mechanism unread.** The back panel's texel is 63 and the frame shows
  130; the stripe texel 197 shows 255; `Grid Selection`'s front card's dominant red
  is 255 where the undoubled texel drew 198 (so this also brightens Fury's Grid
  cards, which the flyer thread had called "duller reds"). Done through the vertex
  colour with `vertex_colour_is_light` off, no shader change. **Not on the base
  campaign's eight cards (`BASE_GAIN` 1.0) nor on `Campaign Selection`'s two
  (`CAMPAIGN_GAIN` 1.0)**: doubled, `01_uplift`'s cyan and white and the HD
  campaign card clamp to flat colour where the earlier fit matched the undoubled
  texels, and no RPCS3 frame of a base `Cell Selection` exists to measure its back
  against. Which materials carry the factor is unread (`basicnonalpha`'s fragment
  block multiplies by a patched `float1`, slot `0x2c`; the value was not read).
- Not drawn: the `blitzed` sliver above the wordmark's ascenders (a layer clipped by the window). The wordmark's
  glow and the bloom past the card's edge draw since 2026-11-18, as the chain's own bloom (the same page).

**The hex field is 32 black hexes.** `bBg_x_y` (black `Hexagon_HD.mip`, colour
`0xff000000`) and `Bg_x_y` (`Hexagon_HD_OUTLINE.mip`, `CM_HEX_Bg`) draw on every
slot; `Outline_`, `Lock_` and `Medal_` stay on the grid's own cells. The pointer
targets stay occupied-only.

**The four emblems.** `Event`/`Track`/`Speed Class`/`Weapons Emblem` are `<Image>`s
with a 96 by 96 rect and no `src`; `oag_ui::screen::Screen::slots` keeps such an
image (`Slot`, data only). The disc ships a white `*_bw.gtf` set named as the
screen's own values: `singlerace`, `timetrial`, `speedlap`, `zone`, `tournament`,
`head2head`, `eliminator`, `detonator`; `venom`, `flash`, `rapier`, `phantom`;
`weaponson`, `weaponsoff` (`Data\FE\Images\<stem>_bw.gtf`), and each circuit's
`FE\TrackSelectEmblem_bw.gtf`. Four of four icons on the frame (single race, the
circuit ring, one-star `VC`, the `X`) are the file their name says, tinted
`150,150,150`. **Mapping by file name, not a table the disc authors, confidence
70**; a mode with no such file (`NitroBattle`, `Custom Grid`, `AI Race`) draws no
picture. `oag_ui_screens::campaign::hd::cell_emblems`; the circuit id to folder
comes from the catalogue (`oag_game::campaign::load` takes `tracks`).

**The brackets.** `<Bracket corner="true">` is now kept as `Screen::brackets`
(data only; `picker::hd` still reads its own). Each rectangle is four marks of
`Data\FE\Images\corner2.gtf` (a 16 by 16 rounded top-left corner,
`docs/formats/gtf.md`), mirrored to the other three corners, flush with the edges,
in the bracket's `Colour`: two rectangles that touch (x 750 to 850 and 850 to 1250)
make the frame's "Y" joints. **Measured on one frame, confidence 65.**
`GridTopBar`, the rule across the card, is a colour-less `Slot` that the frame
draws solid `150,150,150` (confidence 70), and `flyerbarcode.gtf`, authored on the
screen and until now on no sheet, is added to the campaign's sheet and draws.

**The unlock box.** `flyerlogo` carries the next grid's `Logo.gtf` and `NextPoints`
the points still needed (`RequiredPoints` less earned), exactly as `Grid Selection`
draws them, and neither draws once the figure is met or on the last grid.

**Text.** The screen authors every label and value `TitleColor` (`0xFF646464`); the
frame draws headings at `150,150,150` and values at 255 (`cell_text`, **measured on
one frame, confidence 60**, by widget name) - **on Fury's red cards only**
(`CellArt::fury`): the base campaign's cards are white, white values would not read,
and no base frame exists, so they keep the authored colour. `SINGLE RACE`/`VENOM`/the
counter are in capitals where the string table holds `Single Race`/`Venom` (every
campaign, a case rule), and `GridNum`'s `font="Title"` draws in the title face. `CAMPAIGN RECORD` reads
`NONE` with no saved record (the frame does).

**A base frame exists since 2026-11-18** (`hd-menu-cell`: RPCS3 on the compare profile, `Campaign Selection`,
`right`, `cross`, `cross`: `Cell Selection` of `01_uplift`, first cell). Measured on it, **not wired**: the card is
`233, 234, 233`, the headings `82, 82, 82`, every value (`SINGLE RACE`, `VINETA K`, `VENOM`, `ON`, `3`, `NONE`,
`0/3`, `0/18 POINTS`, `1ST` to `3RD`) `0, 178, 231`, and the selected cell's outline the same cyan
(`39, 175, 215` on its antialiased edge) where Fury's is white. One frame, confidence 70. Ours keeps the authored
`TitleColor` on this page.

**Frame chrome (item 3).**

- **A real bug, in the split render path.** `flyer::render_list` calls
  `Renderer::render_with` twice into one encoder; `render_with` fills the quad
  buffer with `queue.write_buffer`, which lands before either pass, so both passes
  drew the *second* call's quads and the first's rules, bullet and `FuryBackdrop`
  neighbours vanished. That is why `Grid Selection` and `Campaign Selection` had no
  top rule or title bullet (item 3's "no top rule"). `Renderer::renew_quad_buffer`
  between the calls fixes it for every card page.
- `oag_hd::frontend::MENU_SKIN.title` was `TitleColor` (`100,100,100`); the frame's
  titles on `Main Menu`, `Grid Selection` and `Cell Selection` are `150,150,150`,
  `HD_Grey` as the title widgets author it (the two diverge in the skin the front end
  loads). Omega's `MENU_SKIN` shares HD's front end and was not changed: checked,
  applies, not wired (no PS4 capture).
- The root authors `<MiniText idstring="FE_SCREEN_TITLE">` at (160, 48): the string
  itself, `SCREEN TITLE`, a placeholder the shipped game draws on every page.
  `NavigationLegend` carries it and draws it through `picker::hd::draw_labels`.
  **Omega draws it too** (2026-12-11): the `wipeout_pc` native port's Track Select and Racebox
  frames (`data/reference/compare-page/omega/menu-track-select`, `gap-racebox`, `theirs.png`) show
  the same small `SCREEN TITLE` caption over the page title, so it stays on Omega.
- A list row's value wider than its resting 280-unit box (the long circuit names on the RECORDS
  page: `SEBENCO CLIMB REVERSE`, `THE AMPHISEUM REVERSE`) is scaled down to fit inside the box's
  insets, HD and Omega alike (ours: the original's racebox lists hold no value that long, and
  its Track Select is a hex grid). A `--menu-page` still labels TRACK with the circuit's own
  name through `catalogue::label`, as the live menus do.
- `ControlTextNavigationButton` (the four d-pad glyphs) and `ControlTextNavigation`
  (`FE_NAVIGATION`, x 260) are siblings of the footer's controller, outside the
  prompts the legend read; they are now a `PromptKind::Navigation` in the legend.

**What was looked at after the change, and not only on Fury** (stills,
a scratch directory, not kept): the base campaign's `cell-select-hd` and
`grid-select-hd` (`d_base.png`, `e_both.png`), Omega's `cell-select` and
`grid-select` (`checks.png`, `om-*.png`), HD's `Main Menu` and Ship Select
(`checks.png`). **Walked live** (windowed, Xvfb, lvp, keyboard, a scratch directory, not kept):
Main Menu, Campaign Select, Grid and Cell Selection on Fury, and one Down press
moving the cursor to the first `Elimination` cell, whose card, `ELIMINATOR` icon,
`THE AMPHISEUM` emblem, `INFINITE` laps and `TARGET 200` line draw
(`live/p12.png`). **Not walked live**: a pointer hover or click on the new page
(the hex targets are unchanged and covered by `campaign_pointer_ground_truth`).

**Omega** (census 2026-10-08, `data/extracted/ps4`): ships its own flyers
(`000_flyer`, `0000_flyer`, `.gnf`/PS4 `.rcsmodel`), a `cellmode_definition.xml` in
`data07`/`data09` and per-circuit `TrackSelectEmblem_BW.gnf`; no `corner2` and no
`*_bw` mode icons under those names. Checked, applies in part, not wired (`load_omega`
draws no flyer and no emblem, and it has no `corner2`); the quad-buffer fix and the
legend's `SCREEN TITLE` caption and `NAVIGATION` entry now draw on its pages too,
because its root skin authors the same widgets - **unmeasured for Omega** (no PS4
emulator), so flagged for the lead rather than scoped away.

**Still open** (item 4, page transitions): the screen authors per-widget
`transition`/`delay` keys (`bBg_0_0` 0.4 s, the emblems 0.05 to 0.275 s, the
right column 0.35 to 0.625 s, `EnableTransition` 0.3/0.5), not curves, and the
page-in is a vertical wipe (`transitiontype="vwipe"`) on the emblems and the flyer logos, which
Grid and Cell Selection play since `hd-vwipe-wire` (each `vwipe` Image waits its `delay` from the page entry,
`oag_ui::screen::entry_draw`; the emblems add a 0.37 s hold; `docs/ghidra/functions/ps3-hdfury-eu/image-widget.md`,
"Wired: page entry"); the other per-widget `transition`/`delay` keys (`bBg_0_0`, the right column) are not played. A tween measured off `trans-campsel-original.png` remains the next step.

### The `Selector` pulse (2026-10-29, `pulse-menu-clock`)

`oag_ui_screens::campaign::pulse::SelectorPulse` is a seconds clock owned by `GridSelection` and `CellSelection`
(`pulse()`/`pulse_mut()`), ticked off the fixed tick by `CampaignStage::tick_ticker` and set by `--menu-picker-seconds`
for `--menu-page grid-select|cell-select`. `tint()` is the law of `GridController_UpdateSelectorPulse` (`0x088a5700`,
confidence 85): a triangle wave from `0xff33a6b9` to white, phase `elapsed * 2.0` wrapped at `2.0`.

- **Period 1.00 s, measured** (confidence 80): 24 PPSSPP frames 83 ms apart of `Grid Selection`'s selected hex, red channel
  of the ring: minima at t = 0.08 s and 1.08 s, plateau at white 0.50-0.75 s and 1.50-1.67 s (the original's `SelectorGlow`
  saturates the plateau).
- **Entry hold 0.35 s, fitted, not read** (confidence 40; **superseded 2026-10-29, `pulse-selector-entry`: there is no hold, see "The pulse has no entry hold" below**): frames 0.04-0.9 s after `Grid Selection` replaced `Main Menu` (3 entries
  x 14 frames, `scripts/psp-menu-pair.py`'s entry clock) read cyan until 0.28-0.40 s, then rise to white by 0.65-0.9 s.
  The entrance animation that holds it is not located. The spread between entries is about +-0.12 s (one entry rose 0.2 s later
  than the other two), so no constant matches a pair better than that.
- **Wall clock stands for game time**: PPSSPP reports `gpu.stats.get` 60 fps actual and 59.94 vblanks/s, and the game keeps no
  frame counter (it measures a delta per frame, `main-loop.md`). Entry hitches are the likely source of the spread.
- The breakpoint on `0x088a5700` never fired in 20 s on a settled `Grid Selection` (armed, listed, CPU running): whether the
  function runs per frame or sets up a looping animation is **not established**; the law is the decompile's, the period is
  confirmed by pixels.
- **`SelectorGlow` is still undrawn**, and it dominates the cursor-hex box: the original reads white-filled with a halo at the
  peak, ours a thin ring. Controlled score on the same `theirs.png` (mean grey difference in the cursor-hex box, `main`'s static
  cyan against the pulse at the recorded 2.07 s): grid 66.3 to 59.3, cell 77.2 to 69.2; the best ours-seconds on a sweep gives
  56.6 and 65.1, so the clock closes about two thirds of what the pulse alone can, the rest is the glow and a ~0.2 s phase miss.

#### The pulse has no entry hold (2026-10-29, `pulse-selector-entry`)

**Confidence 85.** The `Selector` pulse is not driven by `GridController_UpdateSelectorPulse` (`0x088a5700`) on Grid and Cell
Selection: that breakpoint never fired (also in `pulse-menu-clock`). The live update is `GridController_UpdateSelectorStamp`
(`0x088a3e8c`, slot `+0x18` of the vtable at `0x08accca0`; `0x088a5700` fills the same slot of the sibling vtable `0x08accd70`),
which has the same body plus the glow-mask stamp: `*(Selector + 0xf4) = (int)(phase * 150 + 80)` (falling half
`(2 - phase) * 150 + 80`), the stamp `SelectorPulse::stamp` reads off EDRAM. Its cached `Selector` is `*(widget + 0xbc)`.

Conditional breakpoint `[a0+0x2c] & 0x200` on `0x088a3e8c` (PPSSPP 1.20.4, software renderer, USA CHD; `a0` is the widget, phase at
`+0x9c`, front-end clock `*(0x08b317b0)+0x40`), armed on Main Menu and a `cross` press into Grid Selection:

| Run | First hit | Phase at first hit | Then |
| --- | --- | --- | --- |
| Cold boot, Grid Selection (widget `0x8d38320`) | clock 10.983, 0.034 s after the press | `0.0000` | `+0.0667` per 33 ms hit (`2 * dt`), `1.0023` at 11.484 |
| Cold boot, Cell Selection (widget `0x8d75510`) | 25.965 | `0.0000` | same ramp |
| Grid re-entry after earlier visits | 93.099 | `1.1388` (frozen value) | wraps at `2.0` to cyan 0.43 s after the press, white 0.97 s |
| Cell second entry | 36.242 | `0.2801` | same ramp |

- **No hold and no transition gate**: the phase advances from the first frame the widget's flag word has `0x200`; the widget's fade
  `+0x64` already reads `1.0` and the delay `+0x90` `0.0`. The function does nothing but the input polls while `0x200` is clear
  (Main Menu: flags `0xf102`), and the phase stays frozen.
- **The phase persists in the widget across visits** (both widgets live for the whole front end). A first entry since boot starts at
  `0.0`, cyan, and rises at once; a re-entry resumes from the leftover phase. That is what the old "cyan until 0.3-0.4 s, white by
  0.7-0.9 s" fit saw: its repeated back-and-forth trials started from stale phases (1.1388 wraps to cyan at 0.43 s and peaks at
  0.97 s), hence the +-0.12 s spread between entries.
- **Wired**: `ENTRY_HOLD` is gone; ours starts at cyan and rises at once (the original's first entry since boot). `psp-menu-pair.py`
  places a recorded stamp level `t` at `t / 2` s.
- **Re-entry resumes (2026-10-29, `pulse-selector-resume`)**: `CampaignStage` writes each screen's clock back every tick
  (`SelectorPhases`, one for Grid and one for Cell) and puts it on the model it builds next; the session keeps the pair between
  `RACE CAMPAIGN` openings, in memory only (a relaunch is a cold start at `0.0`, as a reboot is). It is frozen while away because
  nothing ticks it off screen. **Chosen: only construction resets it** (the session keeps it through a race and a title change
  alike); what else zeroes `+0x9c` stays untraced, so that part carries no confidence score. Gated on `Campaign::frontend_glow`
  (Pulse PSP; Pulse PS2 inherits PSP's law); the other titles' screens keep a fresh phase. Test:
  `campaign_cursor_ground_truth::the_selector_pulse_resumes_where_the_screen_was_left` (`--drive` reports `screen.pulse_ms`; it
  fails with the wiring dropped). `stamp()` rounds where the original truncates (`trunc.w.s` at `0x088a4074`/`0x088a40b4`),
  a one-step difference inside the measurement.
- **PS2**: `0x001905d8` is the PS2 twin of `0x088a5700`, and `0x0018ee30` the twin of `0x088a3e8c` (2026-11-24, `ps2-pulse-clock`):
  phase at `GridController + 0xa0`, the stamp at `Selector + 0xfc`, read live on PCSX2 on Grid and Cell Selection
  ([`frontend-pulse.md`](../ghidra/functions/ps2-pulse-eu/frontend-pulse.md), confidence 90). The title's ladder is `Text_Draw`'s (`0x001a7fe8`)
  byte at `Text + 0xed`, stepped off the front end's clock `*(0x002e3640) + 0x40`; it runs 22 ticks a cycle (1.1 s) on the PS2, where ours runs 20 (1.0 s), and no step of it shows in the PS2 frame (three grabs per screen, pixel-identical title). **Not checkable against the other titles here**: this is Pulse PSP's widget code; Pure,
  HD, 2048 and Omega front ends were not run.

#### The halo is the front end's bloom, not a `SelectorGlow` image (2026-10-29, `pulse-selector-glow`)

A GE dump (`scripts/psp-ge-dump.py dump`, PPSSPP software renderer, settled `Grid Selection` and `Cell Selection`) lists every
draw of the original's frame. **There is no second draw for the cursor**: one quad, 42x43, `pulse_assets.mip` uv `(114,75)`,
alpha blend (`blendmode` 50), and the sprite's own alpha (decoded from the `.mip`: 15 alpha levels, all of them the ring) holds no
halo pixel. The halo the pair shows (soft, 5 to 12 px wide, bright inside and outside the ring) is the frame's bloom: the
dump ends with the `Bloom_Draw` passes (a 1,320-vertex blur into a second buffer, an 8-vertex composite). `SelectorGlow`'s
lookup stays dead on this screen (confidence 85; the string has one xref, no authored widget).

- **What feeds the bloom is the stencil.** Three prims of the front end's frame write it (`stenciltestenable` 1, `stencilop`
  zpass REPLACE): the footer's tab (ref `0x40`), the card title (ref `0x73`) and `Selector`. `Selector`'s ref differs per frame:
  `0x98` (152) on the Grid Selection dump, `0xb5` (181) on the Cell Selection one, so the glow strength follows something that
  moves (the pulse is the candidate; **not established**, two samples). The mask rules are `docs/rendering/glow-mask.md`'s
  (alpha is the stencil, blending never writes it).
- **Not drawn in ours.** Ours has no bloom on the Pulse front end. Drawing it is a front-end bloom pass over a mask only these
  measured stamps write, using `oag_post::bloom`'s constants; that is a lane of its own (the mask values of the other stamped
  draws, the front end's bloom parameters and where the pass sits in the front-end frame are unread). Drawing a halo shape
  instead would be the stand-in the project forbids. Confidence 80 on the mechanism, 40 on the ref law.
- **Position, measured: `Selector`'s top-left is the hex's top-left minus (5,7).** The same function's literals `5.0` and `7.0`
  (`GridController_UpdateSelectorPulse`, confidence 85). GE dumps: Grid Selection quad `(60,138)` over the hex `(65,145)`,
  Cell Selection `(120,90)` over `(125,97)`. Plain centring of the 42x43 canvas (this build before 2026-10-29) put it at `(60,139.5)`,
  1.5 px low; the ring is 32x28 at `(5,9)` in the canvas, so it now lands on the hex's 32 px width and 2 px down inside its height.
  `oag_ui_screens::campaign::draw::SELECTOR_ORIGIN`. Edge alignment (gradient-magnitude correlation of the 48x48 window around the
  cursor, parabolic sub-pixel peak, `Selector`'s ring against the original's): ours had to move `dx 0.00, dy -1.33` (grid) and
  `dx 0.00, dy -1.17` (cell) before, `0.00, 0.00` on both after. **The reported 1-2 px horizontal offset was not
  reproduced**: the columns agree to well under a pixel before and after; the vertical 1.2 to 1.3 px was the whole error.
- **Score, controlled** (same `theirs.png` as the previous lane, ours at the recorded 2.07 s, mean grey difference in the
  cursor-hex box): grid 59.33 to 52.36, cell 69.25 to 65.05. What remains is the bloom (the original is white-filled with a
  halo at this phase, ours a thin cyan ring).
- **2048/Omega**: not applicable (this widget routine is Pulse's `GridController`; HD's `Selector` keeps `centred_selector_draw`,
  unmeasured). Checked, differs by lack of measurement, not wired.

#### PS2: the selector sits at the hex's top-left minus (11, 14) (2026-10-29, `pulse-ps2-hex-align`)

**Measured off PCSX2 GS dumps, not scaled from the PSP.** Both PS2 screens author the `Selector` as
`width="56" height="56"` over a 43x43 sprite (`CellMode_Definition.xml`, Grid Selection `x=24 y=150`, Cell
Selection the same), and the GS draws that quad at the outline's top-left minus `(11, 14)` on Grid Selection
(hex `(87,247)`, quad `(76,233)`) and on Cell Selection (hex `(155,143)`, quad `(144,129)`), in the 640x448
grid; every outline quad equals the XML. Ours drew the PSP's `(-5, -7)` on a PS2 source (6 and 7 grid units too far
right and down, 12 px and 11 px at 1280x720). `oag_title::MenuSkin::selector_origin` is the per-source value (`None` is
the PSP's `SELECTOR_ORIGIN`; `oag_pulse::frontend::PS2_MENU_SKIN` is `Some((-11, -14))`), read by `grid_draw_list` and
`cell_draw_list`; pinned by `the_ps2_selector_sits_at_the_measured_ps2_offset_not_the_psp_one`. The decompile of the PS2
function (`FUN_001905d8`, [grid-selection.md](../ghidra/functions/ps2-pulse-eu/grid-selection.md)) keeps the `5.0` and `7.0`
literals and the pulse law, so the extra `(-6, -7)` is the stretched art (x: `(56-43)/2 = 6.5`; y: not explained).
**Pulse colour and period on the PS2: the same law as the PSP by the decompile** (phase `2*dt`, wrap `2.0`, `0xff33a6b9` to white),
now **measured on PCSX2** (`pulse-ps2-frame-offset`, 2026-10-29): the four ring quads of a Grid dump carry vertex colours `(47,44,41,37), (92,91,89,88), (100,99,97,96)` (GS 0x80 = 1.0; x2 for 8 bits) and the three channels give one lerp parameter between `0xff33a6b9` and white each frame (`0.21, 0.18, 0.15, 0.11`), so the endpoints are the PSP's; stepping a Grid state in PCSX2 and reading the ring stroke gives minima at frames 18 and 78: a **60-frame period** (1.00 s at the dump's NTSC-timed 60 Hz). Halo strength: not measured (ours' phase is the rest one). Measured against PCSX2's frames
(`scripts/pcsx2-menu-pair.py`, `scripts/menu_hex_offsets.py`, [compare-page.md](../tools/compare-page.md), "Menu pairs: Wipeout
Pulse (PS2)"): the selected ring's gradient offset to the original, **before** `+15.4 / +8.2 px` (grid) and `+13.9 / +7.7`
(cell), **after** `+2.5 / -3.4` and `+1.8 / -3.4`; the unselected hexes (8 of them over both screens) sit at `+0.6..+2.9 / -3.7`,
a frame-level offset to PCSX2's screenshot that `pulse-ps2-frame-offset` settled (2026-10-29): x was `Space::PS2`'s 480/272 pillar, now `16/9` (the
hexes read `-0.3..-0.5 px`); y, a constant `-3.65 px` (2.27 grid units), is the game's own `DISPLAY1/2.DY = 52` that PCSX2 honours (replaying
the dump with `DY` rewritten moves the picture 1 frame row per unit, `DX` and `DBY` do nothing) and that ours does not apply
([compare-page.md](../tools/compare-page.md), "Menu pairs: Wipeout Pulse (PS2)"). In the original's own coordinates the placement is exact:
selector `(76,233)` / `(144,129)` equal the GS quads.
- **2048/Omega**: not applicable (Pulse's `GridController` and Pulse PS2's skin). Pure PSP and Pulse PSP keep `(-5, -7)`.


#### The front end's bloom, wired for the cursor (2026-10-29, `pulse-frontend-bloom`)

Claim: Pulse PSP's front end draws the original's bloom, keyed by the stencil values its widgets stamp, so the selected hex on
Grid Selection and Cell Selection shows the original's halo. **True for the cursor**, with the card title, the footer tab and the
other screens' stamps still to wire (below).

- **The bloom's parameters are the race's, read** (confidence 85). The dump's four closing prims: a 1,320-vertex blur whose
  vertex colours are exactly the 11 kernel weights (`0x14`, `0x1e`, `0x28`, `0x32` on 240 vertices each, `0x40` on 360: 2:2:2:2:3
  taps times 120), a 2-vertex clear, a second 1,320-vertex blur, and an 8-vertex composite with the alpha channel protected
  (`pmsk2` 255), `GU_PSM_8888`, the 240x136 scratch buffers. The four lists are built once by `Bloom_Construct` into the
  `g_bloom` singleton, and the only xrefs to `g_bloom_composite_strength` (`0x08ab2344`), the weights (`0x08ab2348`) and the
  buffer size (`0x08a84cf0`/`f4`) are reads inside the list builders: nothing rewrites them for the front end. So
  `oag_post::bloom` is reused unchanged (one `Bloom::new`, `prepare`, `composite`); no second bloom.
- **The mask, measured out of EDRAM** (`memory.read` at `0x04000000`, the displayed buffer, 480x272 at stride 512; frames stopped
  at six pulse phases per screen). Grid Selection: alpha `4` on 127,242 pixels (the clear), `1806` = 42x43 pixels carrying the
  `Selector`'s reference (the **whole quad**, ring and transparent texels alike: alpha test is off at its prim), `1120` the card
  title's glyph quads, `392` = 28x14 the footer tag at `64`. Every other Pulse screen has the same `64` footer tag and its own
  stamps (regions measured, their widgets not identified): Main Menu a `14526`-pixel area at `110` plus `3652` at `128` and `2674` at `115`, Track Select `3958` pixels cycling and `1628` at
  `255`, Ship Select `1680` cycling plus 20 pixels of `247`. The bright pass multiplies the colour under each stamp by it, so
  the halo comes out box-bright, and the clear's `4` blurs to nothing as in a race.
- **Does the ref follow the pulse? Yes** (confidence 85). Over 150 samples the `Selector`'s reference ranges 80 to 229, steps of
  10 per game frame (`150 / 15`), and each GE dump's reference sits within one of `80 + 150 * t` for the tint `t` that dump's
  quad was drawn with (grid `0x98` at t 0.48, `0xb1` at 0.65, `0x66` at 0.15; cell `0xb5` at 0.67). It is the same triangle as
  the tint, so the halo pulses with the ring: `SelectorPulse::stamp`. Where the code issues it is not located: `FUN_0889812c`
  (the `Image` draw, flag `+0x2c & 0x200`) stamps `(1 - f) * 150 + 70` (70 to 220, `f` its own 0..1 ramp), which is the same slope
  but not the same range, and the `Selector` is not read through it.
- **What else stamps, from `Text_Draw` (`0x088ce668`) and the `.cod` census** (read, not yet wired). A `Text` with `RealGlow` g > 0 (`Text_ParseValues` stores `RealGlow` at `+0xb8` and
  `PulseMultiplier` at `+0xbc`)
  stamps `g * alpha / 255`, or, while its pulse flag (`+0xc8 & 8`) is set, `(220 - s) * PulseMultiplier` with `s` a byte stepping
  by 15 per `1/20 s` inside 0 to 150 (the card title: 11 levels 70 to 220 in steps of 15, measured). `RealGlow` is an authored
  attribute and was undecoded until now: in `Data.wad`'s front-end `.cod` files it is `128` (16 widgets, the end-race table
  highlights among them), `1` (6 widgets, full-screen fills among them), `100` (4 `title`-font texts at y 199 and 212) and `64` (one:
  `NewsItemTagText`, the footer tag).
- **Wired**: `Draw::GlowStamp { rect, value }` (draws nothing; `place`, `zoom` and the inset move it with its widget), emitted by
  Pulse's grid and cell lists after the `Selector` draw. `Renderer::render_with` draws a list that carries stamps a second time
  into a scratch target of the viewport's size, rewrites that target's alpha (the clear's `4`, then each stamp in list order,
  a pipeline that writes the alpha channel alone: stencil REPLACE, blending never writes alpha), runs `oag_post::bloom`'s
  bright pass and blurs over it, draws the list for real, then composites. `oag_title::Campaign::frontend_glow` (`Some(Measured)`
  on Pulse only) gates it: the other titles drop the stamps (`oag_game::campaign::gate_glow`). Only Clear loads and lists with no
  split-screen scissors take the path. Pulse PS2 shares the title record and so draws it too; its own front end's bloom is
  **not checked** (the PS2 has its own bloom chain, `docs/rendering/ps2-bloom.md`).
- **Score, controlled by phase** (the stamp of each original frame gives its pulse phase exactly, so ours is rendered at
  `0.35 + t / 2` s, `ENTRY_HOLD` plus the rise; mean grey difference in the cursor-hex box `(60,142,100,178)` grid and
  `(120,94,162,130)` cell; `before` is this tree with `frontend_glow` off, equal to `main`): grid 11.73, 47.42, 20.22, 55.44,
  32.48, 39.80 (mean **34.51**) to 0.20, 0.39, 0.36, 0.19, 0.28, 0.31 (mean **0.29**); cell 13.13, 37.96, 89.45, 62.79, 31.04,
  56.45 (mean **48.47**) to 0.25, 0.33, 38.66, 0.31, 0.28, 0.30 (mean **6.69**). The one cell outlier is a frame where the original's
  animated backdrop streak crosses the box (visible in the side-by-side), not the cursor. The earlier lane's `52.36` and `65.05`
  were scored against a single `theirs.png` at ours' fixed 2.07 s, which is phase-unmatched; against two real frames at that fixed
  second the score moves either way with how far the frame's phase is from 2.07 s (grid 17.94 to 25.31 and 58.78 to 16.87), so
  a fixed second cannot score a pulse.
- **Pair clock**: a wall clock does not give the pulse phase (a fresh walk's `seconds_since_entry` was 3.16 s and 3.21 s, and ours at
  that clock read cyan where the original read white). `scripts/psp-menu-pair.py` now stops the CPU for the grab on `grid` and
  `cell`, reads the `Selector`'s stamp out of EDRAM and records `seconds_since_entry` as `ENTRY_HOLD + t / 2` for that level
  (basis: the stamp, good to one game frame); an unwatched entry elsewhere falls back to the midpoint between the press and the
  first poll. Re-made pairs (a fresh boot walk, then ours at the recorded second): the side-by-sides now agree in phase and halo,
  and the window-grab box scores are grid 5.44 and cell 5.77 (against 34.5 and 48.5 before; the EDRAM frames above score 0.29 and
  6.69, the window grab adds about a frame of phase slack).
- **Other pages** (true before 2026-10-29; Main Menu stamps since, see below): Track Select, Ship Select and Main Menu emit no stamps, so their renders are byte-identical before and after
  (`cmp`); the whole-frame differing share cannot rise. They are also still missing the original's bloom (the footer tag, the
  row highlights): that is open work: the card title, the footer tag and `RealGlow` read from the XML (`HANDOVER.md`, open threads, frontend).
- **Main Menu, the title and the fills (2026-10-29, `pulse-glow-rest`).** EDRAM of the displayed buffer on PPSSPP, `Show Logo` (six
  frames) and `Main Menu` (six frames, two buffers each). *Title*: one 3,920-pixel region, bbox `(242,219,461,239)`, reading 70, 85,
  130, 160, 175: the ladder `70 + 15 k` of a `pulse="true"` text, so `BOOT_PRESS_START` (`font="Menu"`, authored `PulseMultiplier`
  none, so 1.0) stamps through `Text::glow_stamp_at`, `frontend::draw_screen_at` emitting `GlowText` after each text once
  `Frontend`'s menu skin carries a glow (Pulse's, `oag_title::MenuGlow`) and its `delay` has run. *Main Menu*: `110` over 14,526 pixels, bbox
  `(49,59,307,219)` (the six idle rows), `128` over 3,652 `(49,49,313,65)` (the help line: `helptext0..6` author `RealGlow="128"`), and a
  pulsing region `(49,31,210,51)` (the selected row, 100 to 220 seen). The idle `110` has no authored source (the rows author no
  `RealGlow`, `TextColor` is opaque): it is the `Menu` widget's constant, `oag_title::MenuGlow::row`, measured. The selected row's
  reference follows the same row's colour pulse (ink and stamp rise together in the frames; the bloom is in the grabbed ink so the
  ink ratio is not a clean measure): ours stamps `70 + 15 round(10 t)` from `Skin::selected_stamp`, `t` the colour pulse - **chosen,
  not measured**: the exact map and the phase against the screen's opening. Wired in `oag_ui::menu::rows::draw_text_rows` (the
  bare-text column, not a settings page), PS2 sharing the record (**inherited from PSP**, not measured on the PS2). *Fills*:
  `Fill::real_glow` is read from the authored attribute (`128` on scrollbars and `tablehighlight`, `1` on full-screen fills) and
  `Fill::glow_stamp` stamps it as written (`Image_Draw`, above); the end-of-race table emits it over the row it moved to - **emitted, not drawn live**: the results screen draws through `Renderer::overlay` (`LoadOp::Load`) and the glow pass runs only on a Clear load, so the stamp reaches no pixel until that screen owns its frame (a census of the other titles' extracted data finds no `RealGlow` outside Pulse). The
  scrollbars and full-screen fills sit on screens ours does not draw from the disc's XML (`menu.toml` pages), so they stay unwired.
  Score (mean grey difference, ours against the original's frame, before then after): Main Menu against the EDRAM frame at
  the matching pulse level (selected stamp 70): selected row `(49,31,210,51)` 13.59 to 1.82, idle rows `(49,59,307,219)` 18.15 to 14.39,
  help line `(49,49,313,65)` 69.44 to 42.13 (our help wording differs from the original's, ours is the project's own), whole frame
  10.79 to 8.98. Title pair whole frame 4.575 to 4.433; the press-start box did not improve at the best phase (the original draws
  `BOOT_PRESS_START` in the `Menu` face, uppercase and wider, ours in `Default`: the stamp follows our glyphs, so the face is the
  gap). Grid, Cell, Track and Ship Select whole frames unchanged. **Pure**: a second EDRAM attempt (this lane) again landed on
  PPSSPP's own memory-stick `Load` dialog (alpha flat at 4), so Pure's front-end stamps stay **not measured**. 2048 and Omega:
  their menu skins carry no `MenuGlow`; their `Text`s' authored `RealGlow` is untouched.
- **PS2**: the compare page's PS2 Grid Selection original also shows a soft halo round the cursor (visible in `pulse-ps2/menu-grid`),
  so drawing one there points the right way; its chain and strength are not compared.
- **Title screen**: `--until "Show Logo"` renders byte-identical before and after.
- **Live path**: `menu_stage` reaches `flyer::render_list`, which for Pulse (no flyer cards) is exactly one `render_with` with a Clear
  load of the whole list, stamps included; not seen in a window (the Xvfb grab under lavapipe came back black).
- **Pure**: checked, the same constants. All four Pure `BOOT.BIN`s carry the weight table with `0xaf` in front of it, byte for byte.
  Whether Pure's front end stamps, and where, is **not measured** (an EDRAM readout was tried and landed on PPSSPP's own load dialog, alpha flat at 4), so nothing is wired for it. 2048 and
  Omega: not applicable here (HD's front end draws through its own pipeline, `frontend_glow` is `None`).

#### The front end's bloom, wired from the widgets' own attributes (2026-10-29, `pulse-glow-stamps`)

Claim: Pulse PSP's front end draws the glow its widgets author, read from the disc's XML onto `Text` rather than coded per screen.
**True for the footer tag and for every `pulse="true"` text; partly false for "from the XML" on the card title's clock.**

- **`Text_Draw` (`0x088ce668`) decoded further** (confidence 85, decompiled and met in EDRAM). The stamp is `RealGlow * alpha / 255`
  (`+0xb8`, default 0), and **whenever the pulse flag `+0xc8 & 8` is set it is `(150 - s + 70) * PulseMultiplier`** instead (`+0xbc`,
  default `1.0`, `Text_Construct` `0x088ccbe8`). **`Text_ParseValues` sets that flag from the XML's `pulse="true"`**, so the
  pulse path is not gated on `RealGlow > 0`: every `pulse="true"` text stamps. `s` is a byte stepped by 15 for each `1/20 s` of the game
  clock (`DAT_08b317b0 + 0x40`), 0 up to 150 and back (bit `0x80` is the direction); the first draw runs the catch-up loop from tick 0 of
  the global clock, so **its phase has no law against the screen's entry** (ours starts at `s = 0`, 220, when the screen opens:
  **chosen, not measured**). Grid Selection's `GRID 1` read 115 and 130 in EDRAM, both on the 70 + 15 k ladder.
- **What the disc authors.** `GRID 1` (`Grid Selection`'s `Title`), `SINGLE RACE` (`Cell Selection`'s), the track names on Track
  Creation (`Moa Therma`, `White`, `Talon's`, `Junction`, `Black`) and the title screen's `BOOT_PRESS_START`/`BOOT_PRESS_ANY2` are
  `pulse="true"`; `PulseMultiplier="0.4"` appears only on `Menu` elements, which `Text_ParseValues` does not read. The footer tag
  `NewsItemTagText` is the one authored `RealGlow="64"`. The earlier note that a `pulse` has "no oscillation parameters" stands:
  the ladder is the code's, the flag the XML's.
- **Wired.** `oag_ui::screen::Text` carries `real_glow` and `pulse_multiplier` (read off `Values`, `Text::glow_stamp(seconds)` gives
  the byte). `Draw::GlowText { value }` stamps the glyph quads of the text draw before it (`Renderer::render_with` keeps the
  quads the last text laid out). Grid and Cell Selection (`campaign::draw::push_text`) and the picker body
  (`picker::body`, Track and Ship Select) emit it after every text; `NavigationLegend` appends the tag's `GlowStamp` (value
  authored, box measured). `gate_glow` drops both variants on a title that does not bloom; the picker path is gated the same way
  (`MenuStage::frontend_glow`, `capture::menu_page`). Wipeout Pure's root authors no glow on its tag (loader report line
  `nav legend: Confirm+Back`, Pulse's reads `..., tag glow 64`).
- **The glyph quad of the original is ours grown one pixel left and up** (**measured**, confidence 65, one string): Grid
  Selection's `GRID 1` covers 269..332 x 92..112 in EDRAM (1120 px, 64x20 box) where ours lays its glyphs at 270..332 x 93..112;
  growing each by one pixel left and up gives 51 columns to the original's 56 (the `1` is 5 wide to its 6). The residual is open.
- **The footer tag's box** is the EDRAM readout, 28x14 at (29,234), the glyph quads of a string the original fills at run time
  (`AAA` in every capture; ours draws no tag text, still open): value authored, box measured (confidence 75, one string).
  Ours stamps the box over the empty tab, so the halo is the tab's blue, not the original's white text glow.
- **Scores** (mean grey difference, `(x0,y0,x1,y1)` boxes on the re-made pairs; `before` is `main` at `1ef83e129`):
  - Card title `(264,88,338,116)`, Grid Selection, EDRAM frames phase-matched on the card's own stamp (115 -> ours at 0.36 s,
    130 -> 0.31 s): **18.50 -> 1.10** and **21.43 -> 1.13**.
  - Card title `(262,30,420,60)`, Cell Selection pair, window grab, phase **fitted** (best of the 20 ladder steps, no
    EDRAM alpha for that frame): 38.09 -> 1.67; Grid pair, same fit: 30.52 -> 1.42.
  - Footer tag `(26,231,60,250)`, every pair: 47.27 -> 32.51 (the rest is the missing `AAA` text).
  - Whole frame: grid 5.74 -> 5.43, cell 4.66 -> 4.14, Track Select pair 21.04 -> 17.99, Ship Select pair 8.73 -> 8.64: none worse.
- **Not wired**: Main Menu's regions (`14526` px at 110 and two more): no widget carrying them was identified, and the
  census above (`RealGlow` 128/1/100/64, `pulse` on the texts listed) names none that sits on that screen, so they are code-side;
  Track and Ship Select emit stamps from the picker's own clock (`picker.seconds()`), so their phase is as arbitrary as the
  original's and no EDRAM alpha was read for them; the title screen's `BOOT_PRESS_START` (`pulse="true"`) stamps in the original
  by the code above but is drawn by `frontend::draw`'s own path, unwired and unmeasured; the text colour pulse
  (`FUN_088cd2b8` mixes the colour toward white by `s / 150`) is not drawn. The 392-pixel and 1120-pixel boxes are the only EDRAM
  alpha readouts; Cell, Track and Ship Select need their own (`scripts/psp-glow-mask-dump.py` style).
- **Pure**: not wired; its root authors no tag glow, and no Pure front-end alpha was read.
- **PS2**: shares the title record and so draws these stamps; the PS2 chain's strength is not compared.
- **2048/Omega**: not applicable, HD's front end draws through its own pipeline (`frontend_glow` is `None`; HD pickers
  use `picker::hd`, which emits no glow).


## The footer legend flows (HD and Omega), 2026-11-23

HD's and Omega's `NavigationController` ignores the x each prompt authors and lays the row out from the `NAVIGATION` word
([HD law](../ghidra/functions/ps3-hdfury-eu/navigation-legend.md), [Omega's](../ghidra/functions/ps4-omega-eu/navigation-legend.md)).
Ours now does the same: `oag_title::legend::LegendFlow` (`FrontEnd::legend_flow`: HD `gap 20`, word `44` on, pen snapped; Omega
`gap 20`, word at the glyph's width plus `14`, no snap; `None` for Pulse, Pure and 2048, which draw as authored),
`NavigationLegend::with_flow` (`oag_ui_screens::campaign::footer::flow`) and `oag_ui::font::ink_width`, the original's
`Font_MeasureString` (ink extent from first left edge to last right edge, each pen rounded up when `snap`; the draw stays
unsnapped). A word's width is read off the face's glyph records (bearing and ink width kept in `oag_ui::font::Cell`); the
positions are worked out at draw time, so a page that hides `Back` leaves no gap. `Campaign::flow_footer` puts Cell
Selection's extra prompts (Difficulty, and Omega's Records, which the original draws before it and ours used to drop) on the
same cursor.

**Scores**, `hd/menu-*` pairs re-rendered from the committed flags on `main` and on this branch; the region is
`(150,955,1100,70)` of the 1920x1080 frame, mean absolute RGB difference; whole frame is the page's own mean grey:

| Pair | legend region before -> after | whole-pair mean grey before -> after |
| --- | ---: | ---: |
| `hd/menu-cell-select` | 16.71 -> 4.02 | 2.81 -> 2.34 |
| `hd/menu-grid-select` | 10.76 -> 3.57 | 2.90 -> 2.63 |
| `hd/menu-campaign-select` | 9.78 -> 2.95 | 3.32 -> 3.06 |
| `hd/menu-ship-select` | 9.28 -> 1.99 | 3.04 -> 2.77 |
| `hd/menu-track-select` | 9.22 -> 1.93 | 4.59 -> 4.32 |
| `omega/menu-cell-select` | 45.06 -> 29.29 | 12.61 -> 11.94 |
| `omega/menu-grid-select` | 39.58 -> 32.75 | 15.95 -> 15.67 |
| `omega/menu-campaign-select` | 38.76 -> 31.66 | 43.10 -> 42.81 |
| `omega/menu-ship-select` | 35.49 -> 24.74 | 20.16 -> 19.73 |
| `omega/menu-track-select` | 33.43 -> 22.68 | 19.07 -> 18.64 |

On `hd/menu-cell-select` the first ink column of every prompt is at the original's: 288, 460, 502, 639, 682, 771, 814 (ours
and theirs, threshold luminance 90 over rows 975 to 1010); the other four pairs agree on 288, 460, 502, 639 and 682. The
Omega regions stay high because the original's backdrop and the shadPS4 frame differ over the whole row; the pair's prompts sit
within 3 px (`omegas_footer_prompts_flow_to_where_the_original_draws_them`). HD: `hd_legend_flow_ground_truth`, and
`ink_width_ground_truth` pins `helv.fnt`'s widths at scale 0.8 (156.0, 120.0, 72.8 unsnapped; 159.8, 123.4, 73.6 snapped).
Omega's Records and Difficulty draw black against the other prompts' grey (Difficulty's colour is as before; Records is newly
drawn in it) and the colour was not looked at here. Omega's `omega/menu-cell-select` baseline is `main` with its old Records
arm, so Records is not drawn over Difficulty in it. The root page (`--menu-page main`, no pair beside the frame `hd/gap-main`)
puts Confirm after `NAVIGATION` at the original's spacing (20 against 22 px) with no room kept for the hidden `Back`; the
page's own scale and offset still differ from the frame (the `gap-main` note). 2048's front-end root authors no
`NavigationController` (`the_2048_root_authors_no_footer_legend`): **checked, differs** (nothing to flow).

#### The card title's ladder is its own counter (2026-11-23, `pulse-psp-cell`)

`Text_Draw`'s pulse byte and the `Selector`'s `+0x9c` phase run apart, so a pair pins each: the title's stamp `220 - 15 k` (k 0 to 10, 1/20 s a step, 1 s period) is read from the displayed
buffer's glow-mask byte over the title's glyph box (EDRAM, CPU stopped) and ours' `SelectorPulse::set_text_seconds` (`--menu-title-seconds`) draws that step, while `seconds` (the
`Selector`'s) keeps its own. **Not a function of the front end's clock**: 20 samples of `*(0x08b317b0) + 0x40` against the byte on Cell Selection matched no constant offset (6 of 20 at best),
so the counter is its own (confidence 70, one session; the `Text_Draw` counter's source is unread). Cell Selection's title box (260, 34, 150, 50) went from 1065 px over 40 grey to 18 on one frame
(`docs/tools/compare-page.md`, "Pulse Cell Selection: the footer, the tag and the title's glow phase"). The cursor hex box on the same frame: 0 px over 40 grey, mean abs 0.14: the halo
asked for in "The halo is the front end's bloom" is drawn.

#### The card title on Pulse PS2 has no halo (2026-11-24, `ps2-title-no-pulse`)

The PS2's `Text_Draw` ladder byte (`Text + 0xed`, `0x001a7fe8`) ran 75, 90, 105, 120 and 135 across the grabs of
[`frontend-pulse.md`](../ghidra/functions/ps2-pulse-eu/frontend-pulse.md), and the original's title box is the same picture in all
of them (greatest grey difference 1 on Grid, 0 on Cell). Ours drawn at each ladder step, then with no title stamp, scored against
the six grabs of both screens (three each; the adopted pairs are the third; title box share over 40 grey, Cell / Grid):

| ours' title | Cell | Grid |
| --- | ---: | ---: |
| follows the `Selector`'s seconds (before) | 10.95 | 13.31 |
| ladder pinned at its dimmest step (`--menu-title-seconds 0.5`, stamp 70) | 10.94 | 5.12 |
| **no stamp (now)** | **10.07** | **4.94** |

The dimmest step and no stamp are within a point of each other, so the share alone does not separate them; the crops do: the
original's `SINGLE RACE` and `GRID 1` have no halo at all and the dimmest step still draws a faint one. **No stamp**, confidence 75
(six grabs, one pixel-identical title per screen, a crop at the size a player sees). What is left in the Cell box is the glyph
placement, not the halo. Why the counter does not reach the PS2 pixels is **not known** (a lerp or a pass `Text_Draw` does that the
PS2 does not composite were not read).

`oag_title::MenuSkin::pulse_text_glow` carries it: `false` on `oag_pulse::frontend::PS2_MENU_SKIN`, `true` on every other skin.
`oag_ui_screens::campaign::draw::push_text` skips a `pulse="true"` text's `Draw::GlowText` on a skin with it off (Grid and Cell
Selection only). Not covered, unmeasured on PS2: texts that stamp a fixed `RealGlow`, the Picker's panel texts (`Team Selection`,
`Track Selection`) and the generic screens' texts. Test: `the_ps2_card_title_stamps_no_glow_where_the_psp_one_does` (fails with the
skin field read nowhere or set `true`). Pulse PSP, HD and Omega Cell/Grid pages, and the PS2 `menu-team` page, render pixel-identical
to the build before. **Not checkable on HD/Omega**: they have no `frontend_glow`, so no title stamp is drawn there to begin with.
The `Selector`'s halo on the PS2 was a different shape from ours' (small, offset up and left in the original, a broad round bloom
in ours); closed the same day, next section.

#### The selector's halo on Pulse PS2 is the ring's own texels through the PS2 chain (2026-11-24, `ps2-selector-halo`)

Claim: ours' halo on Grid and Cell Selection is the original's shape (small, up and left, a dark hex interior). **True, confidence 85.**

**What the original draws.** PCSX2 GS dumps of the settled screens (`scripts/pcsx2-drive.py gsdump`, `scripts/pcsx2-gsdump.py`; one
Cell and one Grid, two fields each) list, after the page's draws, the five bloom passes of a race
([`ps2-bloom.md`](../rendering/ps2-bloom.md)): a 320 x 224 downsample (`ALPHA 0x88`), 896-triangle taps with the vertex colours
`16 32 32 64 32 32 16` twice, and a composite at `FIX 0x40` whose quad is **640 x 448 with its corner at (-5, -5)**. The groups whose
`FRAME_1` has `FBMSK` 0 (the ones that write the frame's alpha) are two: the clear to `(0,0,0,0)` and the 56 x 56 `Selector` quad
(Cell group 21, Grid group 25; `TEST` `0x316f5` / `0x315f5`: alpha test `LESS`, `AFAIL` = FB only, so every fragment lands). Its vertex
colour is `(123..101, ..., 127)`, so the alpha it writes is the sprite's texel alpha times `127/128`: a ring, with the transparent
interior and corners at 0. The card title, the footer tab and every hex outline carry `FBMSK 0xff000000` and write none, which is also
why the title shows no halo above. `Selector + 0xfc` (the stamp `int(80 + 150 t)`, [`frontend-pulse.md`](../ghidra/functions/ps2-pulse-eu/frontend-pulse.md))
never reaches the mask on the PS2.

**What ours did**: the PSP's rule (a 42 x 43 stencil stamp over the whole quad at the pulse's value, background `4`) through the PSP's
chain (11 taps at 240 x 136, composite at 1:1): a broad round bloom that also lit the hex's teal fill under the transparent interior.

**What ours does**: `oag_title::MenuSkin::glow_by_texel` (`true` on `oag_pulse::frontend::PS2_MENU_SKIN` only) makes
`push_selector` emit `Draw::GlowTexel` instead of a `Draw::GlowStamp`. The renderer copies the sprite's quads into the mask pass (the
`fs_stamp` fragment samples the sheet's alpha for a sheet quad), clears the mask to 0 (`PS2_BACKGROUND`, no floor of 4), drops value
stamps, and blooms through `oag_post::ps2_bloom` built for the front end's 640 x 448 frame (`Ps2Bloom::with_frame`: the same 5 pixels are
`5/640` and `5/448` of the viewport, where a race's 512 x 512 makes them `5/512` of both). Tests:
`the_ps2_selector_stamps_its_texels_where_the_psp_one_stamps_its_quad` (fails with the skin field `false`),
`a_texel_stamp_blooms_where_the_sprite_is_opaque_and_nowhere_else` and `a_texel_stamp_after_a_fill_blooms_nothing` (`oag-game`
`render::glow_tests`), `the_front_end_frame_shifts_the_composite_by_its_own_fractions` (`oag-render`, `#[ignore]`, GPU; fails if
`with_frame` is not applied).

**Measured on the pairs** (two PCSX2 grabs per screen, `Selector` box over 40 grey on the 1280 x 720 pair, main's code against this
change on the same `theirs.png` and flags; boxes Grid (140,370,140,115), Cell (280,200,130,120)):

| grab | pair | `Selector` box | whole frame |
| --- | --- | ---: | ---: |
| 1 | cell | 24.13 to 5.26 | 2.75 to 2.43 |
| 1 | grid | 5.24 to 1.61 | 1.85 to 1.79 |
| 2 | cell | 5.69 to 1.78 | 2.27 to 2.21 |
| 2 | grid | 9.24 to 3.12 | 1.83 to 1.72 |

Before the `with_frame` shift the same four boxes read (race-frame shift, 5/512): 4.42, 1.31, 3.70, 1.39 on an earlier pair of grabs;
the 640 x 448 shift took them to 1.87, 0.50, 1.72, 0.88 on those grabs. The crops (original, before, after) agree on shape and offset;
ours' halo stays a little brighter on the upper left, and the tint follows the phase read from RAM.

**Unchanged, byte-identical** (decoded RGBA, main's binary against this change): Pulse PSP `menu-cell`, `menu-grid`, `menu-main`; Pulse
PS2 race pairs `moa-therma-white` and `zone-talons-white-z5` (the race chain keeps `Ps2Bloom::new`, 512 x 512).
The Main Menu's, the pickers' and the generic screens' stamps were left on the PSP's value stamps and chain here; the next section
measures them.
**2048/Omega**: not applicable (Pulse PS2's front end; HD and Omega draw no `frontend_glow`).

#### The Selector's sprite is the only alpha writer of Pulse PS2's front end (2026-11-24, `ps2-fe-glow-pages`)

Claim: Pulse PS2's Main Menu, pickers and generic screens draw the PS2's own row glow, not the PSP's. **Measured: the PS2's own row
glow is none.** Confidence 88 (the registers of one dump per screen; no alpha replay was run, the claim is the absence of any write, which `FBMSK`
states directly).

**What the original draws.** PCSX2 GS dumps (`scripts/pcsx2-drive.py gsdump`, decoded with `scripts/pcsx2-gsdump.py`; the first field
of each) of five screens: the title (`PRESS START BUTTON`, the legal line, the logo), Main Menu, Profile (a generic `<Menu>` list),
Ship Select (the picker) and the pause menu over a Zone race. Each runs the five bloom passes after its page (the 320 x 224
downsample, two 896-triangle blurs at `FIX 0x80`, the composite at `FIX 0x40`, [`ps2-bloom.md`](../rendering/ps2-bloom.md)), so
the chain runs on every screen. What differs is the mask: counting the groups whose `FRAME_1` has `FBMSK` 0 (the ones that write the
frame's alpha), the page itself has **none**. Only the clear to `(0,0,0,0)` and the passes' own clears and blurs write alpha:

| screen | page groups | page groups with `FBMSK` 0 |
| --- | ---: | ---: |
| title (`PRESS START BUTTON`) | 2-9 | 0 |
| Main Menu | 2-16 | 0 |
| Profile | 2-17 | 0 |
| Ship Select | 2-46 | 0 |
| pause over a race (menu groups 424-442) | 19 | 0 (the race's own glow batches before it still write, 395-410) |

Every text, row, help line, footer tab, panel and header carries `FBMSK 0xff000000`: the mask is `0` outside a `Selector`, the
downsample reads `rgb * 0 = 0`, the blurs add nothing, and the screen has **no halo at all**. A capture agrees with it: the Main Menu's
selected `RACE CAMPAIGN` is white with no bloom, and the pause's rows are as flat. The PSP's `Main Menu` stamps `110`/`70..220`/`128`
from the `Menu` widget; the PS2 pressing has no such stamp (the same dump of the title shows the logo's halo is the artwork's own
texels, drawn at `FBMSK 0xff000000`).

**What ours did**: the PS2 skin inherited `oag_title::MenuGlow` from the PSP, so every row and help line stamped through the PSP's
chain wherever the list had no `Selector` (a list with one already dropped value stamps): a broad halo on every Main Menu, Options
and pause row that the original does not have. The picker panels' and footer's value stamps were the same case.

**What ours does**: `oag_pulse::frontend::PS2_MENU_SKIN` carries `glow: None` (the rows, the help line and the boot/title texts all
read it: `oag_ui::menu::rows`, `oag_ui::frontend::draw`), and `oag_game::campaign::gate_glow` takes the skin and, where
`MenuSkin::glow_by_texel` is set, drops every `Draw::GlowStamp` and `Draw::GlowText` (picker and campaign texts), and `drop_value_stamps` does the same to the footer
legend's list (its tag stamp), which is appended after the gate: only
`Draw::GlowTexel` survives, so a `Selector` blooms through the PS2 chain and a screen without one blooms nothing. Tests:
`pulse_ps2_menu_rows_stamp_nothing` (`oag-ui`, fails with the PS2 skin's `glow` back to the PSP's record),
`the_ps2_front_end_keeps_its_texel_stamp_and_drops_the_value_stamps` (`oag-game`, fails with `gate_glow` reading no skin).

**Measured on the pairs** (two PCSX2 grabs each, `data/reference/compare-page/pulse-ps2/menu-*` captured by
`scripts/pcsx2-menu-pair.py`, whose `WALK` gained `main` and `options` here; ours rendered by the base binary and by this change on
the same `theirs.png` and flags; mean absolute grey over the box, PIL L, 1280 x 720; boxes main rows (100,90,820,600), options rows
(100,90,820,400)):

| pair | grab | rows box | whole frame |
| --- | --- | ---: | ---: |
| main | 1 | 7.33 to 4.06 | 5.63 to 3.86 |
| main | 2 | 7.34 to 4.07 | 5.49 to 3.72 |
| options | 1 | 3.39 to 2.32 | 4.61 to 4.18 |
| options | 2 | 2.56 to 1.24 | 4.01 to 3.48 |

Re-capture noise on the same state and binary, from the two grabs: 0.01 grey on the main rows box (7.33/7.34 before), 0.8 on the
options one (a different footer and state phase); each pair's improvement (3.3 on both main grabs, 1.1 and 1.3 on options) is
past it. The footer box (0,600,1280,120), where the `AAA` tag's own halo sat (the legend appends its `RealGlow` stamp after the
page's gate; the original's tab writes no alpha), reads main 4.94/4.95 to 4.62/4.63, options 5.82/6.10 to 5.50/5.78. Grid and Cell are **byte-identical** (decoded RGBA) before and after: they already dropped their value stamps behind the
`Selector`'s texel stamp. Ship Select (the picker) changes only at the footer tag (whole frame 4.65/4.74 to 4.60/4.69): its panel
texts drew no halo in ours before. The Options pair was moved under a law measured on the Profile page (a four-down walk from the
Main Menu landed there; same `<Menu>` widget and `Additional` skin); no Options dump was taken. The pause: the PS2 pause
over a Time Trial of ours, before and after, against the Zone pause above (not the same race; no pair): the rows' halos are gone and
the picture reads as the original's flat rows.

**Unchanged, byte-identical** (decoded RGBA, base binary against this change): Pulse PSP `menu-cell`, `menu-grid`, `menu-main`,
`menu-options`, `menu-racebox`, `menu-single`, `menu-team`, `menu-title`, `menu-track`.
**Left open**: the PS2 title screen has no pair (the dump is the evidence; ours' PS2 title stamps are gone with the skin field).
**2048/Omega**: not applicable (Pulse PS2's front end; no `frontend_glow` on HD or Omega, so no value stamps to drop).

## 2048 menu pairs: what the four worst differed by (2026-11-27, `2048-menu-pairs`)

Wipeout 2048's own pairs (`data/reference/compare-page/2048/menu-*`, 960x544, the same
`theirs.png` before and after; mean grey is `|ours - theirs|` over the whole frame). Method
of the pairs: [compare-page.md](../tools/compare-page.md), "Menu pairs: Wipeout 2048
front-end screens". Format-level evidence:
[2048-frontend.md](../formats/2048-frontend.md), "Faces, glyph tint and header block", and
[campaign-event-card.md](../ghidra/functions/vita-2048-eu-v104/campaign-event-card.md).

| Pair | Before | Code only, old route | After |
| --- | --- | --- | --- |
| `menu-home` | 9.73 | 8.54 | 8.13 |
| `menu-game-mode` | 6.30 | 2.81 | 2.55 |
| `menu-card-0` | 7.83 | 7.01 | 7.01 |
| `menu-card-1` | 7.00 | 5.83 | 5.83 |
| `menu-title` | 3.80 | | 3.80 |
| `menu-map` | 18.04 | | 18.05 (17.49 with the home square, 2026-12-05) |
| `menu-team` | 27.31 | | 27.27 |

The `race-load-late`, `-mode` and `-tip` pairs share the card painter: 19.95 to 20.11, 19.01
to 19.17 and 29.20 to 29.24 (their subtitle now reads `OFFENSIVE WEAPONS ONLY` as the
original's, in a bolder face than its `NEOSANS`).

### Regions

Share of the whole-frame mean (`x0,y0,x1,y1`, grey), before to after:

| Region | Box | `home` | `game-mode` | Cause |
| --- | --- | --- | --- | --- |
| Header | `0,0,440,100` | 1.58 to 1.17 | 2.46 to 0.86 | block above the lattice, glyph past its fade; the rule is left |
| Tile row 1 icons | home `80,185,880,335`, mode `220,95,740,235` | 1.92 to 1.04 | 0.33 to 0.02 | `White2048` |
| Tile row 1 labels | home `80,340,880,375`, mode `220,240,740,295` | 1.79 to 1.52 | 1.65 to 0.91 | `NEOSANS_BOLD`; on `home` the blurred backdrop is under it |
| Backdrop above and below the row | `0,100,960,185`, `0,375,960,430` | 0.93 and 0.91, unchanged | | the original's blurred map |

| Region | Box | `card-0` | `card-1` | Cause |
| --- | --- | --- | --- | --- |
| Badges | `750,0,960,80` | 1.76, unchanged | 1.76, unchanged | `TouchHomeButton`'s badge cluster, unwired |
| Body | `425,185,950,430` | 2.76 to 2.08 | 1.68 to 0.91 | pass group centred (page 0); tabs and bar (page 1); ground left |
| Title panel | `425,90,950,185` | 1.18 to 1.16 | 1.18 to 1.16 | description reads right; face weight left |
| Home square | `0,0,80,80` | 0.65 | see "The home square is drawn" | `TouchHomeButton`, drawn on the map (2026-12-05), still unwired on the card |
| Ground below the photo | `0,430,560,544` | 0.64, unchanged | 0.64, unchanged | the original's blurred map |

### The home square is drawn (2026-12-05)

`newFEshell`'s `<TouchHomeButton>` (`x=16 y=16`) is a `Blue2048` square 44 units wide with a
white house over it, measured off `menu-map`'s original frame. The house is
`data/FE/NewImages/Icon_Home_Header.gxt` (64x64, one channel, a mask tinted white; Omega ships
the same name as `.gnf`), found by name in the base `data.psarc` list. It is drawn by
`CampaignMap`'s `draw_home_button` and loaded with the map's other textures
(`oag_ui::frontend::HOME_ICON`). A tap on the square fires `Home`, or leaves a hosted map.
Escape and the system Back now step back on the 2048 touch screens too
(`Frontend::steps_back`). The square's size is the frame's, not authored.

### The 2048 stills were taken on the entry tick

`--ticks` counts from boot, so a route reaching `GameModeChoice` (tick 245) with no ticks, or
`Home` (tick 249) with `--ticks 40`, shot the screen on the tick it was entered, with every
`transition` widget at alpha 0: no header glyph on either page. The routes now carry
`--press-until-reached --ticks 490` (`scripts/vita3k-2048-menu-pair.py`;
`compare-rerender-ours.py` migrates the older records). This is capture state, not a change to
the game, and its share is the difference between the last two columns above.

### Left open

Each needs the executable (v1.04, `/2048/eboot-vita-2048-eu-v104.elf`) and is not read:

- **`TouchHomeButton` composite** (the home square is drawn and tappable on the map since
  2026-12-05, see "The home square is drawn"; the card's square and the badges are not): the
  card's home square (`x 16..60`) and three badges
  (`x 760..946`). The widget name string `0x81459cc4` is referenced at `0x810fc422` (no
  function is defined there), and the class's source-path string
  `Frontend/Items/TouchHomeButton_Item.cpp` (`0x814595a0`) from `FUN_813cf8cc`. The widget is
  authored (`newFEshell`'s `<TouchHomeButton>`, `x=16 y=16`); its art and layout are not.
- **The header rule** (`x 16..424`, `y 82..86`) and the square's position (16, 16 on both
  frames, ours at the image's rect): not found in any widget, no address yet; the first place to
  look is the screen classes `GameModeChoice_Screen` and `Home`. Measured only.
- **The card's blurred ground** and `menu-home`'s blurred map backdrop: the card is drawn by
  `CampaignEventCard_Draw` (`0x810f1196`); the blur pass is unread. Ours shows the lattice and a
  hex ornament.
- The card's `NEOSANS` (regular) lines draw in the bold `Default` face.

### Omega

- **Description line, pass group: ported.** Omega's `SP.xml` words `M_DESCRIPTION` on 38 of
  its 115 map events, the shared reader draws them, and its hosted map now gets the atlas the
  card measures with
  (`omega_2048_map_ground_truth::omegas_hosted_card_words_its_description_and_centres_the_pass_group`).
- **Card button glyphs `White2048`: checked, applies, wired by the shared painter.** Omega's
  globals define `White2048` and its hosted card now draws the buttons tinted (seen in the draw
  list, `[0.882, 0.894, 0.922]`); no Omega frame of the card confirms the colour.
- **Card tabs in `NEOSANS_BOLD`: checked, applies, not wired.** Omega ships
  `Data/fe/fonts/NEOSANS_BOLD.fnt`, and its eboot's `FUN_013a9040` references both
  `FE_CURRENT_BEST` (`0x0181c50d`) and `NEOSANS_BOLD` (`0x01822a0e`); the hosted map loads no
  role face.
- **Tile labels, tile tint, header block: checked, differs.** Omega ships
  `Icon_Home_Header.gnf` but no `NEWGUI` screens; its front end is HD's `<HorizMenu>`
  (`oag_omega::frontend::TOUCH` has no tiles).

