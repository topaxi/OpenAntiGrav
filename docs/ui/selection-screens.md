# The race box's selection screens

**Status: both of Pulse's screens are read off the disc and drawn, on both
pressings - the panel, its hex grid, its rows, the arrows, the counter, the
rating bars, the livery row on the disc's own skin axis, the lap distance
measured off each circuit, both preview meshes, and (since 2026-09-10) the
slideshow of the circuit's own stills behind the hexagonal window. One
thing is known and unbuilt: the `Loyalty` bar.** Implemented in
[`oag_ui_screens::picker`](../../crates/ui-screens/src/picker.rs) (model, layout, draw),
[`oag_ui_screens::picker::slideshow`](../../crates/ui-screens/src/picker/slideshow.rs)
(the window's state machine),
[`oag_game::preview`](../../crates/game/src/preview.rs) (the 3D pass and
the slideshow's loader) and `crates/game/src/app/session/picker.rs` (the
flow). Captured headlessly with `--menu-page track-select` /
`--menu-page ship-select`, on `pulse-psp-usa`, `pulse-psp-eu` and
`pulse-ps2-eu` alike.

This page is the *picture* half of [race-setup.md](../formats/race-setup.md):
that page reads the XML and the executable, this one says what the screens
look like running and what this build draws in them. The frame around them -
the tab, the footer strips, the row colours - is
[menus-original.md](menus-original.md)'s and is not repeated.

On a window taller than the grid, Pulse's two screens keep their panel and preview where the
disc puts them and move the title and footer to the window's edges
([taller-windows.md](taller-windows.md)).

## How this was measured

`pulse-psp-usa.chd` under PPSSPP v1.20.4 (SDL build) on an Xvfb display at
960x544, twice the PSP's 480x272 so a capture divides by two, photographed
with `import -window root`. **The walk is now a script**:
`scripts/psp-frontend-capture.py` boots from wherever the emulator is,
answers the first-boot dialogs, and screenshots every screen from `Show Logo`
to `Team Selection` - each row of `Main Menu`, `Racebox` and `Single Player`,
every `RACE TYPE` value, both selection screens per entry (twice, a second
apart, for the animation), and the two `*_Help` overlays and the music
select. 54 frames on 2026-09-09 in one run, none committed: they are game
content, and every number below is a reading off them.

## `Track Creation` (the title bar reads `TRACK SELECT`)

| Thing | Where | Authored as |
| --- | --- | --- |
| up / down arrow | (117, 30) and (117, 215), 17x14 | `pulse_assets.mip` at `U=242`, `V=71` / `V=94` |
| counter | (135, 213), `1 / 3` after a glyph | `honey`, `String="1/1"` |
| info panel | (290, 26), 170x200 | `Infogradient`, a `0x2f000000` gradient with all four corners equal |
| hex grid | the panel's top 60 | `hex_bg.mip`, `TxtrWidth=340 TxtrHeight=120` drawn at half size, `0x7fffffff` |
| circuit name | x=304, up to three lines at y=28/43/57 | `Info Track 3.1..3.3`; `2.1/2.2` at 35/50; `1.1` at 43 - `Menu` face, `InfoHexBGColor` |
| circuit outline | between the name block and the first rule | **not a widget** - a mesh, see below |
| three stat rows | y = 166/181/196, title at x=304, value at x=399 | `Info1..3 Title` (`IG_HUD_DISTANCE`, `IG_HUD_LAP_REC`, `ER_RR`), `Info1..3`, `default` face |
| rules | 85x1 white fades at y=25 and y=201; 85x14 `0x3f` fades under each stat row | two mirrored gradient halves each - see below |
| hex window | left, cards at (50,70), (43,65), (36,60), (29,55), 256x128 each | **not on this XML** - the circuit's own `screen.xml`, see below |

**The circuit name wraps into whichever `Info Track N.x` block has the
right line count.** `Talon's Junction White` is three lines, `Moa Therma
White` two; a greedy word wrap against the panel's inner width (170 minus
the group's 14 on each side) reproduces both, which is what
`oag_ui_screens::picker::wrap_name` does. Confidence 80 that this is the rule and not
only the result: two names is a small sample, and the executable's own
`Info Track %d.%d` formatter has not been read.

**The hex grid is a 32x16 tile, repeated.** `hex_bg.mip` is 32x16 on
both discs (the PS2's `hex_bg.pct` too - `HANDOVER.md`'s "a texture
resolution not yet listed" was this), and `Infohexgrid` samples
`TxtrWidth="340" TxtrHeight="120"` of it into a 170x60 rect: ten and a
half tiles across, seven and a half down, at half size. Off a sprite sheet
that read the sheet's neighbours instead of the tile again, which is why
the grid was missing from this build's panel until 2026-09-10 -
[`Draw::TiledSprite`](../../crates/ui/src/frontend/draw.rs) wraps the
tile in the fragment stage now. Confidence 95.

**The rules are gradients, and the XML says so.** Every horizontal line on
both screens is two 85-wide `<Image>` halves with `Color1`/`Color2` at one
edge and `Color3`/`Color4` at the other, the left half fading in from
`0x00ffffff` and the right half fading back out - a line brighter in the
middle than at the ends, which is exactly what the capture shows. Drawn by
[`oag_ui::frontend::Draw::GradientFill`](../../crates/ui/src/frontend/draw.rs),
a variant added for it: nothing else on either PSP title authors one.
Confidence 90.

### The outline is the disc's own mesh, and it is not the flythrough

`Data\Environments\16_Track\FE\forward.vex` decodes to **one mesh, 364
vertices, 356 triangles, bounding radius 805** - a ribbon at the circuit's
own scale, and rendered it is the plan shape of Talon's Junction: the same
silhouette the capture shows glowing on the info panel, with the two bright
marks at the same two places. **So the `FE\<run>.vex` file the
`TrackSelection` class loads is the panel's outline, not the flythrough.**
[race-setup.md](../formats/race-setup.md) had read it as the flythrough's
scene; the size (18 KB against the circuit's 4.25 MB) was the tell, and
rendering it settled it. Confidence 95.

### The hexagonal window is a slideshow, authored per circuit

**There is no flythrough.** What the window shows is a chain of the
circuit's own stills, and the file that authors it is on the disc beside
the circuit: `Data\Environments\16_Track\screen.xml`, which
`TrackDefinition_EnterScreenState` loads into the selected definition's
own state machine and enters at `Info` - the code is in
[race-box-screens.md](../ghidra/functions/psp-pulse-usa/race-box-screens.md#the-hexagonal-window-is-a-per-circuit-screenxml-and-it-shows-stills).
The file is six states two seconds apart, each nested one card deeper:

```text
Info -> Info2 -> Info3 -> Info4 -> Info3 Close -> Info2 Close -> Info
  1        2        3        4          3             2         cards
```

The cards are `<location>\FE\image_01.mip` .. `image_04.mip`, 256x128,
**each already a hexagon** - the crop and the white border are in the
pixels, not in a frame drawn over them - at (50,70), (43,65), (36,60),
(29,55), and each card after the first sits on a `track_sel_shadow.mip`
(128x64 drawn 226x128 from a 113x64 sub-rect, `0xCF000000`) four units
down and right of it. So the picture stacks up over eight seconds and
back down over four, and the "stack of frames" the second capture on
Talon's Junction shows is the chain three deep. The two captures a second
apart that [race-setup.md](../formats/race-setup.md) once read as "the
camera visibly further along the corridor" were two different stills.
Confidence 95: the file's own content, drawn, against the capture.

**The slideshow restarts on every selection**, as the original's
`TransitionTo("Info")` does, and runs off the picker's own fixed-tick
clock, so `--menu-page track-select` is always the first card. Read by
[`oag_ui_screens::picker::slideshow`](../../crates/ui-screens/src/picker/slideshow.rs),
loaded by `oag_raceplay::ship_select::show::slideshow`, and drawn off the front end's own
sprite sheet **extended** with the circuit's cards
(`oag_hud::sprite::Sheet::extended`) - every widget the menus already placed
keeps its rectangle, so nothing is swapped back when the screen closes.

Zone mode enters `Zone` rather than `Info`, off `screen_zone.xml` on the
PSP (`zone_01.mip` ..) and off the same `screen.xml` on the PS2, which
authors both chains in one file and five cards to the PSP's four. A
circuit with no `screen.xml` draws an empty window and says so in the log.

The same file's `<Screen name="Top">` carries the `<Mode3D><Model
name="Ship">` the outline ribbon is loaded into, with an authored pose
(`x=0 y=-300 z=-3700 RotX=1.5 RotY=0.1`, `OriginX=-145 OriginY=13
nearZ=1000 farZ=5000`). **Now read and drawn from, not just carried** -
the camera has no position or rotation of its own (only `Origin`/`nearZ`/
`farZ`; the `Model` is what moves), a fixed vertical FOV and the PSP's own
`480/272` aspect regardless of the panel's shape, and `Origin` is a plain
screen-pixel shift of the viewport's own centre -
[race-box-screens.md](../ghidra/functions/psp-pulse-usa/race-box-screens.md#mode3ds-own-fixed-camera-and-the-child-models-own-pose-2026-09-28)
has the addresses and confidence. `oag_raceplay::ship_select::show::mode3d_view_projection`
builds it; `oag_game::preview::orbit_for`'s own `Track` branch is now dead
code kept only as the fallback for a circuit whose `screen.xml` authors no
usable `Mode3D`. Open: the `Model`'s own rotation composition order in this
renderer's column-vector convention is a plausible transpose of the PSP's
own row-vector one, not confirmed by stepping through a frame. The PS2's
`Origin` is read off its own executable ([mode3d.md](../ghidra/functions/ps2-pulse-eu/mode3d.md)):
it is a switched GS-offset shift (on for the circuit, with the sign measured live; off for the
craft), and the camera's aspect is the grid's own `640/448`.

**The cards fade in on the original, and now here too.** Every `LeftLayer`
on the screen carries a `transition` - a fade-in/fade-out duration in
seconds, on the generic widget class every XML element goes through
(`Widget_CreateFromElement`,
[race-box-screens.md](../ghidra/functions/psp-pulse-usa/race-box-screens.md#leftlayers-own-transition-attribute-is-a-fade-duration)),
not a slide or a scale as the earlier reading of "the second capture shows a
card mid-arrival" left open. Confirmed against a live capture: the panel
(`transition="0.5"`) and the hexagonal window's own first card are both
faint at 130ms into `Track Creation` and settled by 320-480ms, while the
title bar's own `transition="0"` group is solid from the first frame.

Read into `Text`/`Image`/`Fill::transition` by `oag_ui::screen`'s
`LeftLayer` container (inherited by everything nested under it, the same
way `OffsetX`/`OffsetY` already thread down) and applied in
`oag_ui_screens::picker::body` as a linear alpha ramp against
`Picker::seconds()` - **the ramp's own shape is measured, not chosen**:
`Widget_UpdateTransitionFraction` (`0x0888d8e4`, confidence 80,
[race-box-screens.md](../ghidra/functions/psp-pulse-usa/race-box-screens.md#the-per-widget-fade-is-confirmed-linear-2026-09-28)),
the generic per-widget fade every widget kind's own `Update` calls, is
`elapsed / duration` on both its enable and disable branches with no curve
anywhere, confirmed against several thousand live breakpoint hits, not just
the decompile. The hexagonal window's own stills author no `transition` of their own (the
per-circuit `screen.xml` has no `LeftLayer`), so their fade
(`oag_game::preview::CARD_FADE_SECONDS`) reuses the panel's own measured
`0.5`s against `Picker::since_selection()` rather than inventing an
unrelated number - it restarts with the slideshow itself, on every
selection, matching "the slideshow restarts on every selection" above.

**Verify with `--menu-page track-select`/`ship-select --menu-picker-seconds
<seconds>`** - `--ticks` and `--menu-anim-phase` both reach no clock this
screen runs (see the CLI flag's own docs), so this is what stands in for
"play it and watch": `0.0` is the instant the screen opens, and it is
settled by `0.5`. The flag omitted draws it settled, so no still capture
this build already had changes appearance.

### What this build draws differently, and why

- **Distance is the circuit's authored length** (closed 2026-10-29). The original prints
  `<Physical Length>` of the circuit's `stats.xml` (`stats_reversed.xml` for a reversed entry)
  through `%d`: `5178` for Talon's Junction White, `5350` Moa Therma, `4419` Metropia. This build
  reads the same file on the worker thread as the screen opens (`oag_raceplay::authored_length`,
  `crates/raceplay/tests/circuit_length_ground_truth.rs`) and prints it the same way. A circuit
  whose `stats.xml` is absent or authors no length (a DLC circuit may) falls back to the lap this
  build measures off the circuit's spline (`oag_raceplay::circuit_length`, 1.7 to 2.3 per cent
  short; chosen, not measured). Until the worker has read a circuit its row shows `-`. Pulse PS2
  reads its own `stats.xml` from the race archives (PS2 data, not inherited); Pure keeps the
  measured lap (its panel is unmeasured), and HD, 2048 and Omega print `length_rows` of the
  measured lap (HD's `stats.xml` authors `Length="5.2"` in km: checked, applies, not wired).
- **The first row's label is `Distance(m)`**: the class overwrites the XML's `IG_HUD_DISTANCE`
  (`Distance`) with `MSC_DISTANCE` (`oag_title::FrontEnd::track_label_overrides`).
- **An unset record reads `-.--.--`** (`0x08a84914`, drawn by `0x088edd60` for `0` or `0xffff`),
  `oag_title::FrontEnd::track_record_empty`. Pure's panel draws `0'00"00` through its own binary: a
  different literal, not switched on (open).
- **Zone shows the best zone and score** in the second and third rows on Pulse
  (`oag_title::FrontEnd::track_zone_labels`, `--` before one is set). The original also moves the
  distance to `Info2` and blanks `Info1`/`Info3` outside modes 3, 5, 6, 9 and 10
  (`race-box-screens.md`); that part is not wired (open).
- **Lap record / Race record are this build's own store**, keyed the way
  the RECORDS page keys them - circuit, mode and the RACE page's class.
- **The counter is `1 / 3` on a fresh profile in the original**: circuits gate since 2026-10-02.
  The live screen here counts the locked circuits too (2026-12-28)
  ([menus.md](../architecture/menus.md#unlocks-pulses-circuits-and-craft-variants-gate)). A debug
  build unlocks everything and a mounted DLC pack adds circuits, which is what `1 / 11` on the
  compare page was.
- **The outline's sheen differs slightly.** It is drawn through the ordinary mesh pipeline with
  the stand-in light. With the backdrop at the reference's frame the ribbon reads the same darkness
  as the original's over the bright streaks, and the highlights fall in different places. The
  "teal glow" this bullet used to describe was the movie behind the ribbon, read against frame zero.

### The teal streaks behind the panel are the backdrop movie (2026-11-05)

The bright radial streaks and the blurred craft behind the info panel on the `pulse-psp/menu-track`
reference are **`Data\Movies\Backdrop.PMF` at a different moment, not a layer this build was
missing** (confidence 95). The screen authors no streak widget. The movie is the 270-frame loop
every menu plays over. Its right half is bright for frames 34 to 42 (about 0.3 s of nine seconds,
peak at 35), with two short flashes at 105-106 and 160-163. The reference caught the long pass; a
`--menu-page` still drew frame zero, a dark stretch.

Scoring every frame against `theirs.png` on the pixels no widget covers:

| Pair | Best frame | Error there | Frame 0 | Whole-frame `mean_grey`, before -> after |
| --- | --- | --- | --- | --- |
| `pulse-psp/menu-track` | 38 | 2.43 | 13.15 | 13.89 -> 4.46 |
| `pulse-psp/menu-team` | 134 | 1.03 | 1.45 | 6.00 -> 5.90 (stays at frame 0; the move is the DLC list) |
| `pulse-psp/menu-grid` | 169 | 0.45 | 0.47 | 3.60 -> 3.60 |
| `pulse-psp/menu-cell` | 117 | 0.99 | 1.18 | 4.64 -> 4.64 |

The match is exact to the frame: rendering frame 37 scores 13.54 and frame 39 scores 12.53 against
4.47 at frame 38. The three PS2 pairs also show a dark stretch (best frame beats frame zero by
under one grey level), and PS2 plays its own disc's `BG640.IPF` through the same path, so nothing
differs there; PS2 has no Track Select pair yet.

`--menu-movie-frame N` draws a `--menu-page` still at a frame of the movie, and
`scripts/compare-menu-movie-phase.py` finds N for a pair
([compare-page.md](../tools/compare-page.md#the-backdrop-movies-phase-2026-11-05-pulse-track-select-streaks)).

## `Team Selection` (the title bar reads `SHIP SELECT`)

| Thing | Where | Authored as |
| --- | --- | --- |
| arrows, counter | as above; the counter reads `1 / 8` | same widgets |
| info panel | (290, 46), 170x162 | `Infogradient` |
| hex grid | the panel's top 44 | `hex_bg.mip`, `TxtrHeight=88` |
| team name | x=304, y=49 | the `List` widget's first row - no `Text` authors it |
| livery | `skin` text at (319, 71), arrows at x=302 and x=439, y=74 | `skin`, `skin left arrow`, `skin right arrow` (children of the text) |
| four bars | y = 92/107/122/137; title at x=304, bar at x=369 (58x10), value right-aligned to x=449 | `<Item OffsetY="44/59/74/89">`, `pulse_assets.mip` at `U=437 V=1`, backing at `0x7fffffff` |
| loyalty | title at y=163, bar at y=181 (148x10, `U=332 V=72`) | `ER_LOY`, `Loyalty`, `Loyalty Bar` |
| craft | the left half, on the backdrop | **not a widget** - `ship_FE.vex` on a turntable |

**A bar is ten segments and the number beside it is how many are lit.**
Assegai's `8 / 8 / 9 / 7`, Qirex's `8 / 7 / 8 / 9`, AG Systems' `7 / 9 / 9 /
8` and Piranha's `10 / 6 / 6 / 9` on the capture are, digit for digit, the
`<FE speed thrust handling shield>` element under each `PI_Team` in
`Data\Plugins\PI001\Definition.xml` - **the rating table race-setup.md
recorded as unlocated**. Read into `oag_raceplay::catalogue::Team::rating`;
the bar is drawn at `rating / 10` of its width with the texture sub-rect
scaled the same way, so the segments stay aligned. Confidence 95.

**The craft is `Data\Ships\<team>\ship_FE.vex`** (6 meshes, 1,303 vertices
for Assegai).

**The craft sways, it does not turn (2026-10-29, `pulse-picker-clock`).** The
"one revolution every twelve seconds" this page and `orbit_for` carried was
read off two frames a second apart and is wrong: a PPSSPP frame sequence shows
the hull rocking about one pose. Both halves are on the disc. (1) The pose is
`Data\Ships\<team>\screen.xml`'s `Info` state: a `Mode3D` (`OriginX 120`,
`OriginY` 20 to 28, `nearZ 1`, `farZ` the widget default 100) over a `Model`
at `x=0 y=0 z=-13..-16`, `RotX` 0.3 to 0.4, `RotY` 0.4, per team (all eight
pinned in `selection_screens_ground_truth`), drawn through
`mode3d_view_projection` like the circuit outline. The lobby state
(`MPLobby Info`) authors the same model at `OriginX -100`; the start state's
own is taken. (2) The motion is `ship_FE.vex`'s own `Anim Transform`: on
Assegai a 359-frame (5.983 s) loop with a roll of about +-19 degrees about one
axis and a two-cycle bob on another. Confidence 90 (file facts, and our
render at the node's clock matches the capture to 6.9 mean abs grey against
27 with the clock off). **The clock is the node's own time, not the time since
entry**: the model loads before the screen opens (offsets 0.48 to 1.92 s were
read), `node+0x40`, the front end's animation clock at `*(0x08b317b0)+0x40`
(`anim-transform.md`). `--menu-model-seconds` carries it into a still. The
PS2 pressing authors `Origin 120, 20` on its 640 grid with another `x y z RotX RotY`
(Assegai `-6 2 -15`, `0.4`, `0.7`) and **plays it without the `Origin`** (2026-10-29,
`pulse-ps2-ship-pose`): the PS2's `Mode3D` draw adds `Origin` to the GS offset only while
`g_mode3d_origin_enabled` is set, and a PCSX2 frame of Ship Select puts the hull where `x -6 y 2
z -15` alone places it, with the grid's own aspect `640/448`
([mode3d.md](../ghidra/functions/ps2-pulse-eu/mode3d.md), `placed_mode3d`; confidence 70). Against
that frame, box (60,150)-(640,560) at 1280x720, the best of twelve sway phases of ours: mean
abs grey diff 24.36 before (the 12 s orbit) to 8.16 after (original box mean grey 19.81, ours
18.87); the sway phase is matched by scan (`--model-seconds 3.0`), the PS2's node clock has no
recovered address. **The PS2 pair fits it (2026-11-24, `fe-worst-residuals`):** `scripts/pcsx2-menu-pair.py` renders ours at phases a quarter second apart
over the 5.983 s loop, then the neighbours of the best, and keeps the phase whose hull box `(100,200,500,320)` is closest to the frame
(`original.ship_sway_fitted`; a fit, not a read). On `pulse-ps2/menu-team` the phase 0.575 s takes the hull box from 14.74 to 1.99 mean grey and the whole frame
from 4.60 to 2.35; the neighbours score 3.47 (0.55 s) and 2.32 (0.6 s), so a phase is good to about 25 ms. The pair had been made with no
`--model-seconds`, the one pin the script already carried. PSP: `psp-menu-pair.py` reads the clock (`ship_t`), so the PSP team pair needed no fit.
`orbit_for`'s craft orbit is only the fallback for a craft whose own
`screen.xml` authors no `Mode3D`.

**Track Select's stills step every 2 s and cross-fade over 0.70 s
(2026-10-29).** Fitted to 24 phase-read frames of a PPSSPP capture (the
first card and three steps): a linear ramp starting at the step, 0.70 s long,
residual 0.08 summed squares; confidence 70 (frames 0.17 s apart). The cards
a step adds ramp in and the ones it drops ramp out on top
(`Slideshow::draws_fading`, `STEP_FADE_SECONDS`); the earlier 0.5 s arrival fade
and the hard steps were chosen. With the clock on the game's own timer the
photo window is pixel-close (mean abs diff 0.28 grey).

**The airbrake flaps are seated from the race hull (2026-10-27, picker-flaps).**
A Pulse `ship_FE.vex` (PSP and PS2, all twelve teams, `Zone_FE.vex` too) hangs
`AirBrake_Left`/`AirBrake_Right` straight under its turntable `Anim Transform`
with **no locator `Transform` above them**, unlike `Ship.vex`/`Zone.vex`
(`locator2` / `locator3` over each flap). The builder therefore had no hinge to
bake, and a PSP flap, authored in hinge space, drew at the model origin, in the
middle of the hull: Ship Select showed two stray flaps mid-craft while the race
was right (confidence 95 for the file facts: no locator in any FE hull, and the
PSP/PS2 split below, both read off every team's tree and vertex bounds). Measured on every team of both pressings (the four DLC teams
included): carried through the race hull's hinge, each FE flap vertex lands
within 0.0014 model units of a vertex of the race hull's flaps (`Feisar` and `Triakis` carry
an `underbrake_flash` the FE hull keeps as a separate, already placed node, so
the FE flap is a subset). Some PS2 files (Goteki, Feisar, EGX, Triakis,
Harimau, Icaras, and every `Zone_FE.vex`) already hold the flap in model space;
moving those again threw them 2 to 6 units off, so `Model::seat_flaps_on`
(`oag-mesh`) picks, per flap, the placement whose centroid is nearer the race
flap's, and an already placed flap only adopts the race hinge. How the original
seats its front-end flaps is **not recovered**: reading the hinge off the race
hull is chosen, with the vertex agreement as its evidence, not a measured law.

The one path: `oag_game::preview::variant::model_or_default` (live
`PickerStage::load_preview` and the headless `--menu-page` capture both call it)
takes the race hull's entry (`oag_game::preview::race_hull_entry`, the race's own
`oag_title::race::ShipPaths::hull_entry_name`) and calls `preview::seat_flaps`, which
reads that model's `Flap` hinges. Nothing in the preview places a flap on its
own, and the flap swing (`Flap::swung`, `Flap::seat`) shares one vertex
transform. Pinned by `picker_flaps_ground_truth` (`oag-game`; every team, time
trial and Zone, both pressings). The same read found PS2's Triakis race hull
names its flaps `andy_ship:AirBrake_right`/`_left`, which `Flap::collect` did not
match, so that craft's race flaps never deflected; the namespace is stripped now.
HD's Icaras hull names them `Ship:AirBrake_Left`/`_Right` the same way, so its race
flaps were missing too and now deflect (checked on a held-airbrake HD race frame);
PSP Pulse and Pure have no namespaced flap node, so those two are the only models
the strip changes. Whether a node or flag marks which PS2 files hold the flap
already placed was not checked; the centroid comparison is the recorded fallback.
Other titles: Pure's picker draws a pre-rendered sprite (no mesh, no flaps);
HD, Omega and 2048 draw the race hull (`draws_hull`) through the same race
loader, so they carry no front-end twin to seat. HD and Omega checked by
capture, 2048 not captured here (the dumped `.pkg` is PFS-encrypted).

### The craft's swap on HD/Fury, measured 2026-10-10 (hd-ship-select-anim)

Pulse's `ship_FE.vex` turns on a turntable (above). **HD/Fury's does not**:
the race hull (`Data\Ships\<team>\ship.vex`) holds one pose. Method: RPCS3
(`hdfury-ps3-eu.iso`, own `serve`), the Xvfb display grabbed with ffmpeg
`x11grab` into a lossless clip while `scripts/rpcs3-hd-shipselect-film.py`
tapped the pad on a timetable; `scripts/hd-shipselect-series.py` reads the
silhouette (pixels with every channel above 60, in the `SHIP MODEL` frame) per
frame. Clips: a 30 fps run (entry, five steps, 25 s hold) and a 60 fps run
(three steps; 1,080 frames in 18 s, no duplicate frame, so the emulator
presents at least 60 fps there). Reference frames and the per-frame series:
`data/reference/hd-capture/ship-select-anim/`. One boot, two films.

| Thing | Reading | Confidence |
| --- | --- | --- |
| Turntable | **none.** Silhouette identical to the pixel across 18 s of hold (width and height of the 1-99 percentile box constant to 1 px after the settle; frame-to-frame crop RMSE 0.3% where no particle crosses it) | 85 |
| Opening the screen | craft **absent** while the screen's particle transition plays, then **cut in** whole at rest pose, no settle: first frame 119-120 of a press at frame 90, 30 fps, so 0.97 s less about 0.1 s of input latency | 60 |
| Stepping, either direction | old craft cut in **one frame**; **empty frame (wired as 3 frames, 2026-11-19) 3 captured frames at 60 fps twice, 4 once (50-67 ms)**, and 3 at 30 fps (100 ms) in the heavier capture - counted in emulator frames, not a fixed time; new craft cut in solid (no alpha ramp, no slide) | 70 |
| Settle after a step | the new craft appears slightly off its rest size and **eases to it in 0.45 s** (5% left at 26-28 frames of 60). Excess per 50 ms: `1.00 1.03 0.97 0.83 0.56 0.39 0.24 0.17 0.10 0.06 0.03 0.01 0`. Pure scale about a pivot right of and above the hull's centre (Qirex: fit of both silhouette edges to 1 px) | 65 (curve), 40 (what is scaled) |
| Start size of the settle | **per team**: 0.95 of rest (Feisar), 1.08 and 1.12 (two others), independent of the step direction (the same team entered from either side starts alike). **Wired 2026-11-12** (`hd-ship-swap-settle`): the depth fit's target is not reset on a step, so the new model starts at the last one's rest depth and the drawn depth eases to its own at 0.125 a frame (`team-selection-model.md`, "What the update writes over the widget"; the law against this film: "The swap against the 60 fps film" there) | 50 (measured), 85 (law) |
| Particle burst | a red then orange/yellow streak cloud starts about 2 frames after each cut at the left of the craft and decays over about a second; red wisps also drift past with no press. Which is the screen's backdrop and which a step effect is **not separated**; no `.pob` named | open |
| Camera | **The screen's own code, not the widget's authored pose.** `Team_Selection_Definition.xml`'s `<Model name="ShipModel">` authors `OriginX=1220 OriginY=412 x=0 y=0 z=-24 RotX=0.4 RotY=-0.5 nearZ=1 ObeySafeZone=true delay=1.0` (`delay` matches the 0.9 s absence), and `TeamSelectionScreen_Update` writes over the rotation, depth, lens and origin every frame: rest `RotX 0.25`, `RotY -0.6`, vertical field of view `57.3` degrees, origin `(1220, 500)` plus a slide, and a depth stepped by `TeamSelectionScreen_FitModelDepth` until a box of the selected model's `<FE length>` fits a window (`docs/ghidra/functions/ps3-hdfury-eu/team-selection-model.md`). The per-team `Data\Ships\<team>\screen.xml` files are Pulse-lineage leftovers naming a `ship_FE.vex` HD does not ship, and are not this screen's | 90 (static read; five teams' rest frames agree to 4 px) |
| Lens and pitch | superseded by the row above. Before the update was read, the authored pose was drawn with a silhouette fit (vertical FOV 0.41 rad, pitch 0.22, a 0.36 slide; overlap 0.45). Those three numbers are gone: Omega's craft is posed by its own update's rest values (`docs/ghidra/functions/ps4-omega-eu/team-selection-pose.md`, `oag_game::preview::ship_model::matrices`) | superseded |
| Step burst | **not a `.pob`.** The red and gold field is the Fury backdrop widget, `BackgroundAnimFury_Item` (a point cloud of a team hull through the `RadioHead` effect modes, `docs/ghidra/functions/ps3-hdfury-eu/menu-backdrop.md`). A 26 s film with steps at 7, 13 and 19 s shows the cloud thicken around each cut and a gold starburst at about 12 s with no press; HD's `data/psys/*.pob` are weapon, damage and number effects only. Measured 2026-10-10 on RPCS3 (menu-backdrop.md, "The tint is applied in linear light"): the screen is the **`default`** row, `0.125`, like every screen without a row (not white), and a tint of 0.125 reads about 0.4 as bright because it is applied in linear light; this build now draws the backdrop under Ship Select and Track Select that way. The widget's `OnEnable` pulse fires on **screen changes**, not on a team step (five presses, the pulse block did not move), so the step reaction is **not** wired and its mechanism is unlocated | 60 (not a pob), 90 (row), 75 (law), open (step) |

Framing: [`oag_game::preview::ship_model`] (replaces the fixed `hull_orbit` on
HD), on `oag_title::ShipFit`
(`oag_hd::frontend::SHIP_FIT`), inside the Safe Area as the widget's
`ObeySafeZone` asks. Omega's `ShipModel` authors its own pose and its update
poses the craft on other rest angles (see the Omega section of
`team-selection-model.md`); this build draws Omega's hull on that update's rest pose
(`team-selection-pose.md` in `ps4-omega-eu`), with no `ShipFit`. Reference frames: `data/reference/hd-capture/ship-framing/`.

What this build does: [`oag_game::preview::hull_swap`](../../crates/game/src/preview/hull_swap.rs)
holds the measured timings, the craft absent for 0.9 s after the screen opens and
a gap of 3 frames of the screen's 60 Hz update on every step (`GAP_FRAMES`, wired 2026-11-19 from the RAM read: the original's is 3 game frames, once 4; `team-selection-model.md`, "The step against RAM"). The craft's size across a step is the screen's own
depth fit, played frame by frame ([`oag_game::preview::ship_model::FitMotion`],
held by `PickerStage` and ticked at 60 Hz beside the picker's clock, while the
craft is hidden too): the new hull is drawn at the last model's rest depth and
eases to its own, so the start size is per team and follows from the two
models' `<FE length>`. There is no start scale and no measured curve of its own;
the former 1.06 start and the 13-point curve are gone.
Headless stills: `--menu-page ship-select --menu-picker-seconds T` (entry) and
`--menu-picker-step-seconds T` (a step; the model stepped from is the entry
above the selected one, **chosen**: the film's team order is not read).
Omega: checked, differs (2026-11-19). `ship_preview_hull` is `Some("ship.vex")` there and
the swap's timings (opening delay, the 3-frame gap, inherited from HD, unmeasured on Omega) reach it, but the craft has **no settle**: `FUN_015a3b80` eases the fit's
targets into fields nothing reads, so the new craft cuts in at the rest pose (the earlier
"ported by inheritance" reading is withdrawn; `ship_preview_settle` is gone). Its pose is the
update's own rest values (`ps4-omega-eu/team-selection-pose.md`).

**The livery row is the skin axis, as on the original.** `Classic` is the
disc's own string id for the baseline paint (the Japanese plugin
translates it; English falls back to the id), and each further entry is a
`PI_ModelSkin` the team declares (`Alternative`), applied to the preview
hull through the same texture-slot swap a race makes
([ship-skin.md](../ghidra/functions/psp-pulse-usa/ship-skin.md)) and
stored as `race.skin`, which the launched race reads the way `--skin`
does. A team that declares no skin - every HD and 2048 team - gets the
title's *variant* axis on the same row instead, the RACE page's VARIANT.
A skin is offered only when its `<Unlock>` rows pass (`oag_raceplay::campaign::unlock::loyalty_unlocked`, own-team OR any-team; absent when locked, as the original's list builder does), so a fresh profile's row holds `Classic` alone and its arrows are dimmed.
Track Select lists a circuit whose unlock is not met, dimmed, with the line that opens it in the
footer (the original hides it; a project decision, [`pure-campaign.md`](../formats/pure-campaign.md),
"The race box"), and does not confirm it (`oag_raceplay::campaign::unlock`). A `--screen` still
lists only the open circuits. Pulse's French "GAGNEZ 28 POINTS DANS GRILLE 10" is 361 px wide
on the console's 480 px page and wraps its last word to a second ticker line.

**The Loyalty block is drawn on Pulse** (2026-10-02): the title, the dim
backing, the selected team's own running total beside it and the bar,
`150 * min(total, 100000) / 100000` whole pixels wide (`FEScreen_SetStatBar`
as `TeamSelection_Update` calls it; `crates/ui-screens/src/picker/body.rs`). It is a
read-out with no pointer behaviour. A title with no loyalty counter
(`Details::Ship::loyalty` is `None`) still leaves the block out whole.

### The craft's glass and gloss (2026-12-02, `ship-select`)

**The report that the cockpit glass does not seem to render on Pulse's Ship
Select, came out false for the glass batch and true for the gloss over it.** Evidence, PSP
(PPSSPP v1.20.4 software renderer, 480x272, Assegai, the pair `pulse-psp/menu-team` of
2026-11-19, ours re-rendered at the pair's own flags, confidence 85):

- Not a regression. `6edcab6ff` (before the load-time drive) and the main it was branched from
  render the page to identical pixels (`compare -metric AE` 0), live (`--drive`) and `--menu-page`.
- The `Glass_ADD` batch draws. `ship_FE.vex` carries it (`transparent_draws` 1, range
  3390..3501, the same range as the sixth of its six `0x2000` batches); skipping the blended
  draws takes the canopy box (`x 92..110, y 89..107`) from means (63.9, 82.7, 80.8) to
  (44.8, 50.9, 48.8) against the original's (61.6, 77.6, 76.3), and its blurred RMSE (sigma 2)
  from 8.7 to 26.1. Glass in, ours is within 2 to 6 of 255 of the original's mean.
- **What was missing is the extra pass over it.** A GE list of the original at `Team Selection`
  (`scripts/psp-ge-dump.py dump` then `census`, 88 PRIMs) carries exactly six `TEXMAPMODE` 2
  PRIMs, lighting off, `BLENDMODE` `0xaa`, `texsize0` 64x64, with the vertex counts 133, 123,
  47, 5, 5 and 39 of the six batches `shipShape`, the airbrakes and the canopy: the hull's
  extra pass, which the race draws (`oag_render::shine`) and the preview did not.

**Wired** (`oag_game::preview::hull_shine`, reached through `Preview::with_hull_shine` from
`capture::preview_pass::build` and `picker_stage::finish_preview`): `oag_mesh::mesh::shine_pass::build`
picks the batches and `hull_shine::coordinates` generates the coordinates, drawn in the
hull's own render pass after it so the depth test is against the hull's. Two things differ
from the race and are read off the same list: the pass's light pair is **the camera's own
axes**, light 0 `(1, 0, 0)` and light 1 `(0, 1, 0)` under an identity view matrix (the race's
fixed `ENV_BASIS_0`/`_1` pair is the `+0x1a8 == 1` branch; here it is the view-rows branch the
circuits use), and the PRIMs carry the same vertex colours as their ordinary twins. Rule:
`Looks::menu_hull_shine`, Pulse **PSP only**; `--no-hull-shine` leaves it out of a `--menu-page`
capture.

Measured against the pair after (blurred RMSE, sigma 2, whole craft box `x 60..220, y 70..200`):
2.28 before, 1.99 after; mean (22.7, 31.2, 37.5) against the original's (22.6, 31.0, 37.2).
The canopy box: 8.68 before, 8.41 after. Small, and it is not the whole gloss:

- **The original's white glints are explained, not reproduced**: see "The glints ride the sway"
  and "Where the glints come from" below. The six PRIMs' `TEXOFFSET` v = -0.2028 plays no part.
- **The PS2 does not draw it.** The one PCSX2 frame of the PS2's screen
  (`pulse-ps2/menu-team`, a hardware GS capture, not a software pair) carries no gloss and
  ours with the pass drew a long white streak along the wing the original lacks; the PS2's
  screen is unrecorded. So the PSP's measured pass is **not** carried over (checked, differs).
  `the_ps2s_ship_select_draws_no_extra_pass` holds it.
- The pass is white-modulated by the vertex colours only; the race's `HullPassColour` light
  is not read on the menu.

Other titles: HD, Omega and 2048 author no `0x2000` batch on their craft, so
`shine_pass::build` returns `None` there and the rule is unread (checked, differs).
Tests: `shine_ground_truth::the_psps_ship_select_draws_the_extra_pass` and
`the_ps2s_ship_select_draws_no_extra_pass`.

#### The glints ride the sway (2026-12-02, `ship-glints`)

**The pass's normals are turned by the PRIM's whole world matrix, the `<Mode3D>` placement times
the hull's `Anim Transform` sway node, and renormalised; the generated coordinates take no
`TEXSCALE` or `TEXOFFSET`.** Confidence 90. Evidence, the same `Team Selection` GE list
(PPSSPP v1.20.4, Assegai):

- The six mode-2 PRIMs' world matrices are `placed * sway(t)` with `t` = 1.365 s of the
  5.983 s loop: every entry of the normalised 3x3 within 0.0002 of ours, the translation
  `(0, 0.44, -14.814)` exact, uniform scale 36.964. Every vertex of the six batches rides the
  sway node (`xform` 1); the airbrakes' two PRIMs carry their own worlds under it.
- Under that matrix, PPSSPP's rule (`GPU/Software/TransformUnit.cpp` and `Lighting.cpp` at
  `v1.20.4`: the world normal `Norm3ByMatrix43(normal, worldMatrix)` normalised,
  `(1 + dot(normalize(lpos), n)) / 2` per light, the light position read raw whatever the
  light's type, and no UV scale or offset in this mode) gives the dump's own vertices
  coordinates that ours match within 0.0001 on all 352 vertices (normals matched by position,
  then direction, dot 1.0). With the placement alone, as the pass was wired before, they are off
  by up to 0.127 (8 texels) and 0.08 to 0.12 on average.
- `TEXOFFSET` v = -0.2028 and `TEXSCALE` 1.0 are in force on the PRIMs and unused by the
  reference renderer in this mode; the texture is `envtest4bit` (CLUT4, swizzled, 16 greys
  ending `0xe8`, repeat, linear), `TEXFUNC` `0x100` (modulate, RGBA, no doubling), and the
  vertex colours are the hull file's own (per-vertex agreement 0.99 to 1.0 with ours).

Wired: `hull_shine::coordinates`, which `HullShine::write` calls with the hull's nodes at the
preview clock. Tests: `preview::hull_shine::tests` (a node's quarter turn moves `u`/`v`; the
node turns inside the placement; slot 0 is placed alone). Against the pair, flags as the
`pulse-psp/menu-team` pair (blurred RMSE, sigma 2): whole craft `x 60..220, y 70..200` 1.99 to
1.92, canopy `x 92..110, y 89..107` 8.41 to 8.19, the glint line's box `x 93..107, y 115..125`
7.45 to 7.06.

#### Where the glints come from (2026-12-02, `ship-glints`)

**The white line along the left inner wing's upper edge is a depth-precision effect of the
original's draw order, not a texture or coordinate rule.** The line's pixels in the pair are
exactly 255, one per step of a one-pixel diagonal: a saturated double add. The state, read off
the same GE list (confidence 90, a direct read):

| PRIMs | What | Blend | Depth |
| --- | --- | --- | --- |
| 64..68 | the extra pass, `TEXMAPMODE` 2 | `FIXA` white, `FIXB` black: replaces | function 6 (greater), writes |
| 69..73 | the hull's other batches | off | function 6, writes |
| 74..78 | the five `0x2000` batches' ordinary pass | `FIXA` and `FIXB` white: `src + dst` | function 2 (**equal**), no write |
| 80, 81 | the canopy's extra pass, then its glass | additive | function 6, no write |

and the craft's viewport depth is `zscale -240`, `zcenter 65241`, `minz 65001`, `maxz 65481`:
**the whole craft lands in 480 of the 65,536 depth steps.** Where two of the five batches meet
at the same quantised depth, one batch's ordinary pass passes `EQUAL` on a pixel another's
extra pass wrote, and adds its texture on top: the pixel saturates.

**Measured inside the reference renderer (2026-12-04, `glint-wire`; confidence 92).** The dump
replayed in PPSSPP v1.20.4's software renderer, read at the framebuffer's own pixels (nearest
buffer filtering), is the original's frame at the dump's own sway, 1.365 s: 10 pixels of the
craft box `y 70..200, x 60..220` are saturated, one diagonal at `y 104..110, x 94..105`. The same
replay with only the craft's depth range made 100 times finer (`ZSCALE` -24000, `ZCENTER` 41000,
`MINZ`/`MAXZ` 0..65535 on PRIMs 63..81, every PRIM after 81 removed from both) has **none**: the
coarse depth alone makes the line. It changes 150 pixels in all, 27 brighter (the line and a
patch beside the cockpit) and 123 darker: the canopy's two additive passes (PRIMs 80, 81, function
6, no write) tie the hull at the coarse depth and fail, so the original's canopy is dimmer than a
fine depth buffer would draw it.

An offline replay of PRIMs 63..81 under PPSSPP's own rules (`GPU/Software/TransformUnit.cpp`,
`Rasterizer.cpp`, `BinManager.cpp` at `v1.20.4`: matrices in f32, x and y snapped to 1/16 pixel,
the **vertex** depth truncated to an integer, edge functions sampled at `16 * pixel + 7` with the
top-left bias, depth interpolated linearly in screen space from the integer vertex depths and
truncated, the dump's init block seeding the registers) marks a double add on 8 pixels of the
box: **7 of the 10 saturated pixels, all 10 within one pixel, one false** (at `y 71, x 90`). The
control (the finer range) marks none. Vertex depth rounded instead of truncated: 6 hits, 2 false.
The earlier replay's 49 false pixels came from comparing against the pair, whose sway (0.082 s)
is not the dump's; re-posing the vertices could not stand in for the frame itself. Texture alpha
is not modelled (PRIM 63 is alpha-tested). Commands: `scripts/psp-ge-depth-ties.py frames` and
`predict` (`--prims 63:81 --box 70:200,60:220`) on a `Team Selection` dump.

**Wired (2026-12-04, `glint-wire`).** On Pulse PSP the craft is drawn in the original's order
into the original's steps (`oag_game::preview::stepped_hull`, over
`oag_mesh_render::mesh_render::stepped`; `Looks::menu_hull_depth` carries `ZSCALE` -240 and `ZCENTER`
65241 as Title data, PSP only): the alpha-tested batches; the extra pass of the opaque `0x2000`
batches, replacing and writing; every other opaque batch; the `0x2000` batches' ordinary pass,
added where it ties; the canopy's extra pass; the glass. Every pipeline of it runs a vertex entry
that moves the vertex's depth onto its integer step, as PPSSPP truncates the vertex depth, and a
fragment entry that truncates the interpolated depth again and writes it back as
`(65535 - step) / 65536`, so batches on one step compare equal. The ordinary pass's `EQUAL` is
drawn `LessEqual`: once a batch's own extra pass has written its steps nothing at its pixels is
farther, so the two pass the same fragments, and `LessEqual` asks no `@invariant` position.
Truncating only per fragment instead puts a dark band across the canopy (canopy box RMSE 11.5
against 9.0, below).

Measured against the original (craft box `y 70..200, x 60..220`, a pixel saturated when every
channel is at least 250):

| Frame | Original | Ours before | Ours after |
| --- | --- | --- | --- |
| the dump's own pose (sway 1.365 s), against the dump's PPSSPP frame | 10 | 0 | 7, all 7 on the original's pixels |
| the compare pair (Assegai, sway 0.082 s) | 8 | 0 | 9: 6 on the original's, 3 within one pixel |

On the pair, RMSE against the original after a 1.5 px Gaussian blur: whole craft 2.25 before,
2.19 after; canopy (`y 89..107, x 92..110`) 9.15 and 9.04; the line (`y 115..125, x 93..107`)
9.54 and 6.08. HD, Omega, Pulse PS2 and Pure's Ship Select, 2048's and Pulse PSP's and HD's grid,
and Pulse PSP's Ship Select with `--no-hull-shine` are byte-identical before and after.
Frontend frame time on a windowed run (debug build, a loaded machine): the UI pass's median
2.61 and 2.95 ms before, 2.93 and 2.61 ms after, no difference past the noise.
`shine_ground_truth::the_psps_ship_select_draws_the_glints_on_the_inner_wing` holds the
picture: without the steps the craft has no saturated pixel.

### The player's turn of the craft on Pulse (2026-12-02, `ship-select`)

Pulse's own `Ship Select` has no player control of the craft (its update drives the
`Anim Transform` sway alone); the **right stick turns it here, ours, mirrored from the closest
relative**: HD's law ([team-selection-model.md](../ghidra/functions/ps3-hdfury-eu/team-selection-model.md),
"The player's own turn, pan and zoom": dead band 0.2, `1/30` rad a frame, an eighth of the way
a frame, wrap at `3.1459`, 181 idle frames then `0.05` a frame back to rest), as
`oag_pulse::SHIP_CONTROL`, `FrontEnd::ship_control`, PSP and PS2 identically (a pointer drag
turns it too, as it does on HD). **Turn only**: `zoom_scale` is zero
(`ShipControl::zooms()`), so the zoom button, the wheel and the left stick do nothing, and the
d-pad is never taken from the list. Reason: the craft sits in the left half of a fixed
`<Mode3D>` camera beside the stat panel; HD's zoom narrows the lens by up to 30 degrees and
would run the craft into the panel, and the pan has nothing to move. The turn adds to the
authored `<Mode3D>` rotation (`picker_stage::draw_preview`), about X and Y as HD's does.
**The turned craft is refitted to the frame it rests in** (`oag_game::preview::craft_frame`,
`ShipControl::keeps_in_frame`, Pulse's data; HD and Omega keep their own fit). HD refits its
craft every frame to a box in a window (`ship_preview_fit`); Pulse has no fit, so a craft
turned side-on, being longer across the camera than at rest, ran off the frame and over the
screen's left edge. The refit makes HD's two moves on the craft's vertex bounding box: the
depth moves away until the turned box's projected size is no larger than the box's own at rest
(the window), and the picture slides until the box is centred where the rest box is. At rest
(turn zero) the authored `<Mode3D>` pose is drawn untouched: the craft region is pixel-identical
with the refit off and on (live frames, 0 differing pixels in the craft's frame; only the footer
ticker moves). Chosen, not measured: the window is the rest box, and the fit is solved each
frame from the eased turn rather than stepped as HD's depth is. Turned right, side-on, up and
down all stay in the left frame clear of the stat panel (read in a six-frame sheet). Tests: `drive_ground_truth::screens::the_right_stick_turns_pulses_ship_select_craft_and_it_returns_to_rest`,
`a_side_on_pulse_craft_does_not_run_off_the_screen`, `ship_model::control::tests::pulses_law_turns_the_craft_and_does_not_zoom_or_pan_it`
and `craft_frame::tests`.
HD and Omega are unchanged (their laws have a non-zero `zoom_scale`).

**The glass keeps its ties** (2026-12-28). The canopy's extra pass and the glass (PRIMs 80 and 81) compare
`GREATER` in the original, so where they share a depth step with the cockpit behind them they are not drawn.
At 480x272 that only dims the canopy (the replay above). At a player's resolution whole triangles of glass
drop out and return as the craft sways: at 2560x1440 the glass covers 5,234 to 6,118 pixels of the cockpit box over
twelve frames of the sway, and 8,946 to 9,176 once it wins its ties. So those two passes are drawn
`LessEqual` here (`mesh_render::stepped::Role::Over`), a chosen difference from the original; the glints of
the ordinary pass stay. The fault is the same with and without a texture pack.

**A turned craft is drawn at float depth and lit from the viewer** (2026-12-27). The rest pose is drawn
in the original's 480 depth steps, ties and glints included, because the original shows them there;
from below the same steps tie the two faces of a thin wing
([batch-cull.md](../rendering/batch-cull.md), "Hulls"). Pulse's Ship Select hull (`ship_FE.vex`) has an
all but black underside, so on a black screen a turned craft vanished. While turned, an opaque surface
facing the viewer never reads darker than its own picture under a light that grows from nothing at rest
to 0.28 at a quarter turn (`oag_mesh::turned_craft`, chosen). The back and the sides do carry a picture
(livery, engine, hull lines), only drawn near black by the authored vertex colours; the underside's picture
is near black itself, and there a flat grey joins in. A flat grey everywhere, which this was at first,
covered the paint: Assegai turned to its back read as an unpainted model.
`a_pulse_craft_keeps_its_glass_at_rest_and_its_livery_from_behind` and
`a_pulse_craft_turned_underside_shows_no_patches` hold both.

### The row a fresh profile opens on (2026-11-23)

A profile that has never picked a team opens Team Selection on the list's **first row** on both PSP titles, which is
not the same team:

| Title | Fresh-profile row | Evidence | Confidence |
| --- | --- | --- | --- |
| Pure (PSP, USA) | `FEISAR`, the definition's first `PI_Team` | PPSSPP software renderer, a new memory stick, a profile made with `New` and saved, then cold-booted and walked by pad from the title to Single Race's Team Selection (`scripts/psp-menu-pair.py pairs --title pure --ids team`); the same row on the 2026-10-29 capture of another fresh stick | 85 (two fresh sticks, one walk each) |
| Pulse (PSP, USA) | `ASSEGAI`, counter `1 / 8` | `pulse-psp/menu-team` pair, fresh memory stick | 80 |

Ours carries the Pure row as `oag_title::RaceDefaults::fresh_team` (`Measured`); every other title's is `None`, so the
stored team stands, and on a fresh profile that is `oag_raceplay::DEFAULT_TEAM` (Assegai, which is Pulse's first row).
"Never picked" is `race.team_chosen` in `settings.toml`, set the first time the player moves Ship Select's cursor,
confirms a team (single seat, or seat 0 of a split) or changes a TEAM row (`Race::pick_team`). Opening the screen on the
fresh row only shows it (`Race::open_team`): `race.team` is shared across titles, and storing Feisar there would open
Pulse's Ship Select on Feisar for a profile that only looked at Pure's list. `Race::opening_team` is what both screens
open on; the `--race` default team is untouched. Whether HD, 2048 or Omega open on
their first row is not measured here (Omega's Ship Select pair shows the original on the first unlocked craft and ours
on the top hex: the same field would carry it once measured).

### Pure's cursor arrow and footer frame (2026-11-23)

Pure's `FE Screen` (the screen every Pure menu is nested in, `Skin.xml`) authors the footer frame and three widgets a list
places itself. What each is and how ours draws it now:

| Widget | Authored | Original (PPSSPP software, USA) | Ours |
| --- | --- | --- | --- |
| footer rule, five ticks | colour-only `<Image>`s in `MainAnim6/8/10/11/12/15`: `x=21 y=251 444x1`, ticks at x 21, 59, 88, 126, 226 | drawn | `menu::frame::read` takes the frame screen's fills as marks (a fill over the whole screen is the ground and is not: Pulse's opaque black under its movie) |
| dot at (28.4, 216) | colour-only, `MainAnim4` | drawn | the same |
| dotted rule | `dotline.mip` (8x1), `x=28.5 y=218 438x1 U=0 V=32 TxtrWidth=432` | 54 dashes | the sub-rect runs past its texture, so the frame draws the texture's repeats, as the GE wraps texture coordinates |
| `ArrowSelect` | `FETextures.mip` `U=53 V=0` 6x11, `MenuHighLightArrowColor`, at (0, 0) | beside the selected row, at the menu's scale | `Frame::select_arrow`, placed by the Pure picker's list and the chain screens (`Frame::select_arrow_at`) |
| `ArrowScrollUp`/`Down` | (9, 39) and (9, 209) | absent on all seven frames (no list scrolls) | drawn by a list only while rows sit past that end of its window (`Frame::scroll_arrows_for`; our own `menu.toml` pages, the chain screens and Pure's pickers); measured on the original below, "Pure's lists scroll" |

**The arrow's placement, measured.** On Team Selection with the cursor on rows 1, 2 and 3 (one walk, a fresh profile) the
arrow's drawn pixels span x 11 to 16 and y 49 to 61, 67 to 79 and 85 to 97: it steps with the row pitch (18), its top 4 grid
lines below the row's text origin (`Menu y=45`), its left edge 11 left of the row's x (`MenuXOffset` 21; the texture's
first column is blank, so the sprite starts at x 10), and 13 rows tall, the 6x11 texture at `MenuScale` 1.15. The same
position on Single Player, Class, League, Track, Tournament and Tournament Class Selection (cursor on row 1). The
executable's placement code is not read; confidence 70 (three rows, seven screens, one title). A list which
scrolls shows its scroll arrows, measured below ("Pure's lists scroll"). With the
scroll arrow at y 209 gone from the frame's fixed marks, the frame's content bottom moves to the dot at y 216, so our own
`menu.toml` pages on Pure fit one more row (MAIN shows RECORDS, GRAPHICS shows MSAA), still above the dotted rule.

**The description line.** Team Selection types the selected team's own string, `Text->Team Selection->Team->Feisar`
(`You know where you are with a Feisar ...`), the key form the chain screens read (`Text->SCREEN->MENU->VALUE`), at the
chain screens' measured type-in law (`oag_ui_screens::campaign::footer::typein`: 58 characters a second, a 3.12 s hold,
looping). On the pair's frame both sides show `YOU KNOW WHE_`. **Closed 2026-11-23 (`pure-sr-track`):** the line's advance was the pen law and its scale, not a face
constant: Pure's pens step up to whole pixels and `TextInfoScale` is 0.8 (`docs/ui/menus-original.md`, "Pure's text
pens step up to whole pixels"). Its height was a constant offset: on five pairs (`menu-sr-track`, `menu-sr-class`,
`menu-sr-league`, `menu-t-class`, `menu-t-sel`) the original's ink is rows 222 to 228 where the viewport's 217 plus the
`TextInfo`'s `y="1"` put ours at 221 to 227, so the first line draws `footer::DESCRIPTION_TOP` (1 px) lower (measured,
confidence 70). **Second and third lines (`pure-leftovers`):** a grab of `menu-team` and `menu-t-sel` 2.7 to 2.9 s after the
screen opens shows all three lines, their ink rows 222, 232 and 242: the lines are 10 px apart (`footer::DESCRIPTION_LINE_GAP`,
confidence 75; `TextInfoGap` undeclared in `FEGlobals`, the viewport's 32 px shared among three lines would be 10.67). **Mode
select** types its own line too, `Text->Single Player->Mode->Arcade` (and `Tournament`, `Time Trial`, `Zone`, `Free Play`), which
ours had left empty; the dashed rule above it follows the line. `TextInfoNumLines` is undeclared, the three `Text` children
are the lines. The glyphs' own geometry is `docs/ui/menus-original.md`, "Pure's glyph quads are whole pixels".

### HD's hex grids pan under a finger (2026-10-09)

**Chosen, not measured**: the original is a pad-only PS3 game, so every line
here is this build's own, with no confidence score. On both HD hex grids
(`Team Selection`'s `NAVIGATE TEAM` and `TrackHexSelection`) a horizontal
touch drag pans the columns, through the front end's one touch-scroll model,
`oag_ui::kinetic` (the same model long menu pages and 2048's campaign map
scroll through):

- The columns follow part of the finger: `Picker::pan` is a fractional column
  offset (drag travel times `DRAG_GAIN` 0.6, over the 72.2-unit column pitch), and a column slides in at the
  edge it is revealed from while the opposite one slides out, each faded by
  how far it has travelled. The half-row stagger of odd columns eases with the
  pan instead of jumping.
- The selection is the column nearest the centre: once the pan passes 0.6 of
  a column (`picker::pointer::STEP_AT`; half a column, plus a tenth so a
  finger resting on the halfway line does not flip the selection and reload
  the preview as it trembles) the selection steps by one, wrapping, with the
  pad's own `Event::Moved` (selection sound and preview included). Dragging
  right brings the column on the left to the centre.
- On lift a flick coasts on across columns, stepping each one it passes, and
  comes to rest on a column; a slow lift settles onto the nearest column. A
  tap on a coasting grid stops it and selects nothing. A pad or wheel step
  during a coast settles it on the column it steps to. A drag never selects or
  confirms, and a vertical drag does nothing. Pulse and Pure pickers are
  unchanged.
- A drag pans only when the press began on a hex tile (`Pointer::press_at`,
  tested with `hex_contains` against the open cells). A press on the backdrop,
  the info panel, the craft or track preview or an arrow pans nothing and
  steps nothing; a drag that began on a tile keeps panning after the finger
  leaves the grid. Each new press decides again, and a touch-down still
  catches a coast wherever it lands.
- Only a touch produces `Pointer::drag` (`oag_game::main::pointer`); a mouse
  drag does not, so a mouse still clicks cells and uses the wheel.

Calmer on a phone (2026-10-10: dragging was too fast to land on
a specific ship or track). Both were at fault: the grid is authored on a
1280-unit canvas, so on a phone a 72.2-unit column is about 8 mm of finger at
a 1:1 drag, and a light flick (6 columns/s) coasted 3 more columns at the
shared friction, up to 12 at the 24 columns/s cap. The hex grids now take
their own values, `picker::pointer`'s, passed per use through
`oag_ui::kinetic::Extent::{max_fling, friction}` so long menu pages and 2048's
campaign map keep the shared defaults below untouched. The window's DPI is not
consulted: the pointer layer reports grid units only, so the gain is a fixed
fraction, not a physical distance.

| Hex-grid constant | Value | Why |
| --- | --- | --- |
| `DRAG_GAIN` | 0.6 | The columns move 0.6 of the finger, so a column takes about 13 mm instead of 8; the fling speed is read off the scaled travel, so a flick slows by the same factor |
| `HEX_MAX_FLING` | 12 columns/s (shared 24) | A hard swipe coasts at most 4 columns instead of 12 |
| `HEX_FRICTION` | 3.0 /s (shared 2.0) | A flick travels `speed / 3`, a third less; an aimed coast still lands on a column (`FRICTION_RANGE`) |

The model's constants, all **chosen, not measured**:
(The table is the shared defaults; the hex grids override two of them as above.)

| Constant | Value | Why |
| --- | --- | --- |
| `FRICTION` | 2.0 /s | A coast's speed decays by `exp(-2t)`, travelling `speed / 2`: iOS's normal deceleration (0.998 per ms), the feel players already have |
| `FRICTION_RANGE` | 1.0..8.0 /s | The decay an aimed coast may be given to land on the item the unaimed one would stop nearest |
| `SPRING` | 18 rad/s | Critically damped settle: half an item to within 1% in about a third of a second, solved exactly so a long tick cannot make it ring |
| `HANDOFF` | 2 items/s | A coast slower than this hands over to the spring |
| `MIN_FLING` | 1 item/s | A slower lift is not a flick; it settles straight onto the nearest item |
| `MAX_FLING` | 24 items/s | A hard swipe; under one column a tick at 30 fps, since each column passed on `Team Selection` reloads the preview |
| `VELOCITY_WINDOW` | 0.1 s | The finger's velocity is read off this much of the recent past (Android's tracker window); a finger held still that long flings nothing |
| `RUBBER_BAND` | 0.55 | Past an end of clamped content the pull gives `c x b / (c x + b)`, iOS's coefficient; HD's grids wrap and have no band |
| `CATCH_SPEED` | 0.5 items/s | A touch-down on content moving faster than this catches it and swallows its tap |
| `REST_SPEED` | 0.1 items/s | An unsnapped coast (2048's map) slower than this has stopped |

The finger's velocity is estimated by the model from the screen's own tick
`dt` and the per-tick drag, not from event timestamps, so it is deterministic
and unit-tested (`crates/ui/src/kinetic/tests.rs`: fling distance, snap
target, rubber band, bounce, tap-to-stop, wrap, determinism).

### Pure's lists scroll (2026-12-01)

**The disc packs add enough rows to overflow Team Selection, and the original scrolls it.** Measured on PPSSPP (software
renderer, `pure-psp-eu.chd`, a fresh profile) with all seven EU packs installed: each pack zip unzipped into
`PSP/SAVEDATA/` under the private instance's own `HOME/.config/ppsspp/` (the one `scripts/ppsspp-start.sh` makes), eight
`UCES00001D*` folders. The game loads them itself: League Selection then lists Alpha, Delta, Gamma and Omega, each of
those three leagues' Track Selection four circuits, and Team Selection 16 teams. 18 `down` presses then 18 `up` presses
on Team Selection, each held 6 frames with a frame captured after it. Confidence 90: a runtime observation that the
disc's own 162/18 arithmetic agrees with, on one pressing.

| Behaviour | Original |
| --- | --- |
| rows shown | 9 |
| source of the 9 | `Selection_Definition.xml`: each long list's `<Menu>` sits in a `<Viewport x="12" y="45" width="220" height="162">` (233 wide on Track Selection); 162 over the 18-line row pitch. Read from the disc by `oag_ui::screen::Menu::rows_height` and `oag_tables::pure_flow::Flow::rows_height` |
| when the window moves | only when the cursor passes the top or bottom row, then one row a press, no row of lookahead |
| ends | the cursor stops; no wrap. Also on Single Player, Class Selection, League Selection and Track Selection: `up` on the first row stays, `down` past the last stays |
| arrows | `ArrowScrollUp` (9, 39) while rows sit above the window, `ArrowScrollDown` (9, 209) while rows sit below; neither at an end |
| Track Selection | never overflows: a pack adds its own league of four circuits, it does not lengthen a list |
| `allocate="16"` | the 16 listed with the packs is the capacity. With Zone and Medievil also unlocked the roster is 18; whether the original then drops rows is not measured |

**What ours does.** `oag_ui_screens::list_window::ListWindow` is the law, used by the race box's selection screens
(`Picker::fit`, on any layout whose `<Menu>` states a strip and whose title measured a row pitch), by the consoles'
`Team Selection` (`ports/n3ds/drive/src/team_select.rs`) and by the chain's lists. Our race box's Track Selection lists every circuit flat (20 with the packs) where the original's never exceeds
four, so it borrows Team Selection's law: the same widget in the same viewport. Ours lists every entry past 16 (all
unlocked, 18 teams): chosen, not measured. The wheel, a finger drag on the rows and hover/click on a row are ours (a
disc has none): the wheel and drag move the view and push the cursor only as far as keeps it inside, the rule our own
long menu pages follow, and a drag coasts (`oag_ui::kinetic`). `drive_ground_truth::pure_lists` walks the whole thing
with every pack; the unit tests are `picker::listing::tests` and `list_window::tests`.

**Compared** with every pack on at Team Selection, cursor on the last team (16 entries, `unlock_everything = false`):
the nine rows, Harimau to Haironaut, the up arrow and the absent down arrow match the original's frame. The craft is the
same hull at another turntable phase: ours at later ticks shows the original's three-quarter, top and side views of it.
Not matched, older than this section: three pack team names read their ids (`123KlanShip`, `CardboyShip`, `TurboWeevil`
against `Klor`, `CardRacer`, `TurboWeevel`), a pack team draws no description line, and ours shows a stray row of glyph
bottoms under the header rule at the top right.

**Other titles: not checked.** The packs and the `<Menu>` screens are Pure's; no other title's selection screens list
their entries.

## The PS2 pressing

The same two screens, in the same `Selection_Definition.xml`, on the PS2's
own 640x448 grid - every position scaled by (4/3, 448/272), the way the
whole PS2 front end is ([aspect-ratio.md](../ps2/aspect-ratio.md)). Three
things differ, and all three are handled rather than special-cased:

- **`Team Selection`'s widgets carry a player index**: `honey0`,
  `Speed Bar0`, `skin0` and so on, one set per split-screen player, where
  the PSP's are bare (`Track Creation`'s are bare on both). Read under the
  PSP's names by stripping the `0` when a screen has a `honey0` and no
  `honey` (`picker::strip_player_suffix`); the `1` set only exists on
  `Team SelectionSplit`, which a split-screen race box opens for two seats -
  see [the split screen](#the-split-screens-team-selection-2026-10-13).
- **Both previews need the circuit's or the craft's sibling texture set**,
  the same rule a race applies (`oag_livery::entry::ps2_texture_set`); without it the
  outline and the hull both drew flat white.
- **The cards are `.pct`**, found through `oag_pulse::read_image`'s rewrite
  like every other PS2 image, and the PS2 `screen.xml` is plain XML rather
  than dictionary-compressed.

The handful of numbers this module measured off the PSP capture rather
than read out of a widget - the panel's fallback rect, the craft's
viewport, the name block's inset - are multiplied by the grid ratio
(`Layout::scale`) rather than copied.

## The race page before them: SPEED CLASS in Zone and Detonator

On every title, and on RACE REMIX's own page, SPEED CLASS is greyed and reads `Zone`
while MODE is Zone or Detonator, as the original Pulse race box words that row
([race-setup.md](../formats/race-setup.md#the-speed-class-in-zone)). The race runs
Venom, and the player's stored class comes back with any other mode. The Track Select
records and the Team Selection class filter read the class the race runs
(`oag_raceplay::campaign::raced_class`). The row's grammar is in
[menus.md](../architecture/menus.md#a-row-pinned-by-another-pinned).

## The split screen's Team Selection (2026-10-13)

What the originals author for two people picking a craft on one console, read
from the disc and followed where it exists. Evidence: `Selection_Definition.xml`
(PS2 Pulse, `54748/WADS2.WAD`, entry `Data\Plugins\PI001\GUI\Selection_Definition.xml`)
and HD's `team_selection_definition.xml` (`DATA06.PSARC`,
`/data/plugins/frontend/gui/`), both read with `oag-wad cat` / `just psarc cat`.

**PS2 Pulse: both players pick at once, on one page.** `Team SelectionSplit`
(`type="TeamSelection"`, `NavigationButtons="2"`) holds two full widget sets,
`Player 1` first (`Item OffsetY -15`, stats at 79, `Infogradient` at y 9) and
`Player 2` below it (`OffsetY 181`, stats at 274, `Infogradient` at y 204), the
same shape as the single-player screen. Each set has its own `List` with
`focus="true"` and a global of its own (`Team0`, `Team1`), names carry the player
index (`honey0`/`honey1`, `Speed Bar0`/`Speed Bar1`, `skin0`/`skin1`,
`up arrow0`...), and the page has its own help (`Team HelpSplit`,
`MSC_HELP_RC_SS`) and music pick (`Pre Race Music SelectSplit`). `Track
CreationSplit` is the one shared circuit pick that precedes it. Confidence
**95** for the page's structure and **90** for "one player per list on one pad
each" (seen on the original, [below](#the-original-on-two-pads-2026-11-30): pad 2
steps the lower half alone, pad 1 the upper). Two players only: there is no third set.

**HD/Fury: the players pick in turn.** `team_selection_definition.xml` holds
`Team Selection`, then `Team Selection Player 1` (title `FE_SHIPSEL_P1`, its
redirect goes to `Team Selection Player 2`) and `Team Selection Player 2` (title
`FE_SHIPSEL_P2`, its redirect launches), all the one `TeamSelection` page
re-titled, with `TeamRedirectBack` bound by `InputPad="1"` and a
`TeamRedirectBack0` by `InputPad="0"` on the second: the redirect names a pad.
Confidence **90** for the sequence and the titles; what `InputPad`
does was measured later ([below](#hds-and-omegas-split-ship-select-measured-2026-12-01)). 2048's string table carries
the same two ids (`FE_SHIPSEL_P1`/`_P2`); its front end is unread.

**What this build does** (`crates/game/src/app/session/picker.rs` and its `seat`
module, `oag_ui_screens::picker::split`):

- A source that authors `Team SelectionSplit` (the PS2 pressing) **and** a race
  box of exactly two seats shows it: `Layout::read_split` reads the two halves
  back into one `Layout` each. The widget tree is flattened when parsed, so a
  widget's half is read from the player index its name ends in, and from its
  height (below or above the second panel's top) for the unnamed rules and bars
  and the shared `Infogradient`/`Infohexgrid`; the lone `Suggest` line is the
  second half's and the online lobby's status line is neither's. Each half
  draws, points and picks like the single-player screen, on its own seat's
  device. A seat confirms to **hold** its pick (its arrows and counter grey, as the
  original's, [below](#a-confirmed-half)) and the race starts when both hold. What cross and
  Back do to a hold follows the button Back is on ([A confirmed half](#a-confirmed-half)). The footer
  follows the page's `NavigationButtons` (`Back` alone, [below](#the-footer)), and
  each half keeps its own row apart from the single-player pick
  ([below](#what-a-seat-opens-on)).
- **Pulse's PSP pressings, exactly two seats: the PS2's page, borrowed (2026-10-13).** The
  PSP authors no `Team SelectionSplit`; the rule is that anything for Pulse is
  the same on both pressings, so `oag_ui_screens::picker::borrow` builds the page from the
  PS2's numbers (`PS2_SETS`: each player's arrows, counter and stat block, the shape of one
  set written once) rescaled into the PSP's 480x272 grid, with the PSP's own sprites, and
  reads it back through `Layout::read_split`, the function that reads the PS2's. The loader's
  report says `split ship borrowed from the PS2 pressing (placement not measured on it)`.
  **Borrowed, not measured on the PSP: no confidence score.** `FrontEnd::borrows_ps2_split_screens`
  is true for Pulse alone, so Pure's PSP pressings keep the sequence below. **Chosen for the
  smaller grid:** the PSP's faces are as tall in 272 rows as the PS2's in 448, so the stat rows'
  text and the team's name are drawn at the grid ratio (`Layout::name_scale`, the text `scale`)
  to keep the PS2's room for them (stat rows are 16 apart in the PS2's grid, 9.7 in the PSP's).
  Pinned by `crates/ui-screens/tests/split_selection_ground_truth.rs::the_borrowed_page_is_the_ps2_authored_one`
  (the numbers in the PS2's own grid read back as the file's two halves, widget for widget; a
  changed number fails it) and `crates/game/tests/selection_screens_ground_truth.rs`. Stills:
  `--menu-page ship-select-split` (both halves; the 3D craft is the one pass a still carries,
  so only the first half's is drawn, at its own pose) on either pressing, both halves on the
  first row.
- **Each half's craft** is its own seat's pick, placed by the picked team's own
  `Data\Ships\<team>\screen.xml`: state `Info0` for the first half and `Info1` for the
  second, where `Info` is the single-player pose (`Layout::mode3d_model`). Read off the disc
  on all the PS2 pressing's teams, and the same on each: `Info0` `x -10 y 7.5 z -30`,
  `RotX 0.8 RotY 0.9`; `Info1` `x -10 y -6 z -32`, `RotX 0.4 RotY 0.9`. Their `Mode3D`
  `Origin` is not applied, by the PS2's craft rule above. The executable picks the state by
  seat (`docs/ghidra/functions/ps2-pulse-eu/mode3d.md`, "The split screen's state";
  confidence 90). Where the hulls land is measured against the original on Assegai and Auricom
  ([below](#the-original-on-two-pads-2026-11-30)). Checked over all twelve teams on both pressings:
  the hulls stay clear of the first half's counter. Auricom's nose on the PS2 pressing crosses the
  top of the second half's `12 / 12` at some phases of its sway, and the original's does the same,
  drawn over the digits. Pinned by
  `selection_screens_ground_truth` (the states and that each half lands in its own column)
  and `drive_ground_truth::screens::each_half_of_the_ps2s_shared_ship_select_draws_its_own_hull`
  (the live page, by pixel colour).
- **The PSP authors `Info` and `MPLobby Info` only**, so its borrowed page borrows the two
  poses too (`borrow::PS2_CRAFT_POSES`), with `x` scaled by the ratio of the grids' aspects so
  a hull keeps its share of the screen's width. **Borrowed, not measured on the PSP: no
  confidence score.** Any other file with no `Info0`/`Info1` takes the same.
- **Every other source and every other count** gets one Ship Select per seat in
  seat order (HD's authored order; chosen elsewhere). Each opens for its seat,
  titled by the source's own `FE_SHIPSEL_P<n>` when its table has one and by
  `<SHIP SELECT> - PLAYER <n>` otherwise, driven by that seat's device alone.
  Back returns to the seat before.

**Chosen, not measured** (the original authors none of this): the rect a half's
craft takes when its team has no readable pose (the column between its arrows); on
the one-screen-per-seat flow (never the shared page, which is
[measured](#what-a-seat-opens-on)), a seat opening on the team after the previous
seat's, so bare confirms race different teams; two people may take the same team (the draw does not
offer a person's pick to an opponent, and when the two picks differ the
opponent that held it takes the team a person left); the pointer drives
whichever screen is open in the sequential flow, and on the shared page a click
lands on the half it is over, the wheel steps the half under it and a right click
backs out the half under it, else the first; a held seat ignores everything but
back.

### The original on two pads (2026-11-30)

PCSX2 2.9.168 (GS hardware renderer, upscale 2, 16:9), `pulse-ps2-eu`, fresh memory card, the game's own
`Aspect Ratio` on 16:9 (`DAT_00284fe8 = 1`, written over PINE on the Main Menu), both controller ports bound
(`pcsx2-drive.py boot --two-pads`). Route: Main Menu `SPLIT SCREEN VERTICAL` (boot 2: `HORIZONTAL`), Racebox
(Single Race), Track Select, `Team SelectionSplit`. Frames are PCSX2's 1592x896 GS screenshots resized once
(Lanczos) to 1280x720; ours is the live page from `--drive` at a 1280x720 window (`--players 2 --preseat`, the
route in `drive_ground_truth::screens`), both seats on the same team.

**Hull placement: ours matches.** Two cold boots; boot 1 visits the screen twice (leave to Track Select and come
back, so the models load again). Each visit takes 24 to 56 frames of the original at random sway phases. Ours:
122 frames per team, 3 ticks apart, one sway loop. Every original frame was matched to ours by a joint search
over phase and screen offset (the craft bobs as it rolls, so choosing the phase first absorbs a vertical error),
after removing the whole-frame offset every fixed widget shows (ours 3.5 px higher and 0.5 px left: the console's
`DISPLAY.DY = 52` plus half a pixel, [compare-page.md](../tools/compare-page.md), "Display offset"). The table is
what is left, in 1280x720 px, positive meaning ours sits lower or further right.

| Boot, visit | Team | Half | Frames | median dx, dy | dy range | median scale |
| --- | --- | --- | --- | --- | --- | --- |
| 1, 1 | Assegai | upper | 40 | +0.25, +0.25 | -1.75 to +1.75 | 1.000 |
| 1, 1 | Assegai | lower | 40 | +0.25, +0.25 | -1.5 to +2.5 | 1.000 |
| 1, 1 | Auricom | upper | 56 | +0.25, +0.25 | -1.25 to +2.75 | 1.000 |
| 1, 1 | Auricom | lower | 56 | +0.25, +0.25 | -2.75 to +2.75 | 1.000 |
| 1, 2 | Assegai | upper | 32 | +0.25, +0.25 | -1.5 to +1.75 | 1.000 |
| 1, 2 | Assegai | lower | 32 | +0.25, +0.25 | -0.5 to +2.5 | 1.000 |
| 1, 2 | Auricom | upper | 31 | +0.25, +0.25 | -0.5 to +0.75 | 1.000 |
| 1, 2 | Auricom | lower | 31 | +0.25, +0.25 | -2.25 to +1.25 | 1.000 |
| 2, 1 | Assegai | upper | 23 | +0.25, +0.25 | -1.5 to +2.5 | 1.000 |
| 2, 1 | Assegai | lower | 23 | +0.25, +0.25 | -1.25 to +2.25 | 1.000 |
| 2, 1 | Auricom | upper | 24 | +0.25, +0.25 | -1.25 to +1.25 | 1.000 |
| 2, 1 | Auricom | lower | 24 | +0.25, +0.25 | -1.75 to +2.25 | 1.000 |

Per-frame values spread round those medians (3 ticks of ours move the hull about 1 px, so the phase step
alone does not account for the widest; the source is not isolated). Two frames are left out, each with the
animated backdrop flaring behind both hulls (mean difference over 20 grey levels against 5 to 18 for the
rest). Controls on the matcher: with the whole-frame correction removed it reports -3.5 and -0.5, and on frames
with each hull enlarged 3 % it reports a median 2 %.

The union of the hull over the loop (all three visits, frames with a black backdrop round it, offset removed)
agrees within 2 px on every edge:

| Team, half | Original x, y | Ours x, y |
| --- | --- | --- |
| Assegai upper | 223..529, 121..280 | 223..530, 123..281 |
| Assegai lower | 252..533, 416..569 | 253..534, 417..570 |
| Auricom upper | 202..553, 124..314 | 203..553, 124..314 |
| Auricom lower | 235..557, 418..596 | 236..557, 418..596 |

**Confidence 90** that both halves' pose and size, and the path the sway takes, are the original's for these two
teams (a runtime reading in one binary). The sway's timing and period are **not** compared: every frame was
phase-fitted and the PS2's node clock has no recovered address. The other ten teams take the same code and are
not captured. **Auricom's nose** reaches down to row 607 in the original and 606 in ours, over the digits of the
lower `12 / 12`, and both draw the hull over the counter. The upper hull stops at row 314 on both sides.

#### What a seat opens on

Same build, route and day, from `data/saves/pulse-ps2/menu/main-menu-two-pads.p2s`. Every row was backed out
to the Main Menu and entered again; a confirmed pick was raced, paused and quit.

| What was done | Split page then opened on (upper / lower) | Single-player Team Selection then |
| --- | --- | --- |
| fresh profile (two cold boots) | Assegai / Assegai | Assegai |
| single player moved to Feisar, not confirmed | Assegai / Assegai | Feisar |
| split page moved to Qirex / Feisar, not confirmed | Qirex / Feisar | Feisar |
| single player confirmed AG Systems and raced | Qirex / Feisar | AG Systems |
| split page confirmed Qirex / Feisar and raced | Qirex / Feisar (`HORIZONTAL` as `VERTICAL`) | AG Systems |

So the shared page keeps its own two rows, **apart from the single-player pick in both directions**: the first
row until a half is moved, then whatever it was left on, confirmed or not, for both split orientations.
Confidence **90** (a runtime reading in one binary; one walk per row). Both XML pages bind a list to the global
`Team0`, so the file does not say this; the running game does. **Not measured:** whether a half also keeps a
livery (a fresh profile has one), and anything on the PSP, which authors no such page and takes the PS2's rule.

**A reboot drops both rows (2026-12-01).** PCSX2 2.9.148, a private memory card formatted on first run,
`boot --two-pads`. Each time the profile was saved by hand (Profile, Manage Profiles, Save, overwrite) after the
step, the emulator was restarted cold, the game autoloaded the profile, and the split page was opened:

| Saved after | Split page after the reboot (upper / lower) | Single-player Team Selection |
| --- | --- | --- |
| split moved to Feisar / EG-X, not confirmed | Assegai / Assegai | not changed before the save |
| single player moved to Feisar and split to AG Systems / EG-X, neither confirmed | Assegai / Assegai | Assegai |
| split confirmed AG Systems / EG-X, raced, quit | Assegai / Assegai | not read |

Confidence **85** (a runtime reading in one binary, one run per row). Whether a **confirmed** single-player pick
survives a reboot was not tried.

Ours: `Session::shared_rows`, one per half, written on every move and confirm and kept for the run of the game.
The first half's pick reaches the race through a copy of the settings, and a moved half leaves the settings
alone. The one-screen-per-seat flow is unchanged.

**Departure from the original across a restart (decided 2026-12-25).** Once both halves confirm, the first
half's pick (team and livery) is stored as the player's own, as a confirmed single-player Ship Select stores it,
and after a restart the first half opens on the stored pick (`Session::stored_lead`, read once as the game
starts, so a pick made later in the run does not move the page). The second half stores nothing and still opens
on the first row. There is one stored pick, so a single-player pick also shows on the first half after a restart,
as it does on a one-screen-per-seat page. Pinned by `drive_ground_truth::ship_pick_saved` (PSP and PS2, over a
quit) and `drive_ground_truth::screens::the_ps2s_shared_ship_select_keeps_its_own_rows_and_shows_back_alone`
with its PSP twin (a stored Feisar on the first half, rows kept over a leave, both picks in the race, the
setting moved only by the two confirms).

#### The footer

The original shows **`Back` alone** (both boots, both orientations); single-player Team Selection, which authors
no mask, shows `Help`, `Music playlist`, `Confirm` and `Back`. The page authors `NavigationButtons="2"`
([menus.md](../architecture/menus.md), the `NavigationButtons` census). Confidence 90. A selection screen's
footer now reads its screen's mask (`Prompts::of`), and one that authors none draws as before; the borrowed PSP
page carries the same `2`. `Confirm` still confirms from the pad, and the pointer confirms on a half's panel or
craft column. Pinned by the two tests above (the hints on screen).

#### The dim `skin` arrows

With one livery the original draws both arrows nearly black. The law is static on the PSP:
`TeamSelection_BuildLiveryList` sets all four vertex colours of both to `0x1fffffff` when the list has one
entry and `0xffffffff` otherwise ([race-box-screens.md](../ghidra/functions/psp-pulse-usa/race-box-screens.md)).
A PCSX2 GS dump of both PS2 pages shows the same sprites (12x12 at `(288, 75)` and `(312, 75)` of
`pulse_assets`) with vertex RGBA `(127, 127, 127, 15)` under `ALPHA 0x44`: `0x1f` halved onto the GS's
128-is-one scale. Confidence **95**.

Interior of the left arrow on near-black (1280x720 px; the sprite sits at about (816..836, 202..222) single and
(816..836, 67..86) upper half), median RGB:

| Page | Original | Ours, 0.35 alpha | Ours, `0x1f` |
| --- | --- | --- | --- |
| single-player | (27, 29, 27) | (87, 88, 88) | (30, 31, 31) |
| split | (22, 24, 23) | (87, 89, 88) | (24, 26, 25) |

Ours is 2 to 3 levels brighter (31/255 against the GS's 15/128, and the GS truncates); one value is kept for
both pressings. **The split page is darker because of draw order:** each half authors its 72-row
`Infogradient` (`0x2f000000`) *after* the name block, so it shades the team name, `Classic` and the arrows
(original name and `Classic` peak 216 and 210 against 255 before this change, ours now 208). The single-player
panel's gradient is authored first and shades nothing. Pinned by
`selection_screens_ground_truth::pulses_psp_pressings_borrow_the_split_ship_page_and_pure_does_not`, on both
pressings.

#### A confirmed half

Measured 2026-12-01 on PCSX2 2.9.148 (GS hardware renderer, upscale 2, 16:9), `pulse-ps2-eu`, both ports bound,
with single-frame GS dumps of the split page: neither half confirmed, pad 1 confirmed (twice on one boot, once
more on a second), and pad 2 confirmed.

| Widget of a half | Unconfirmed, vertex RGBA | Confirmed, vertex RGBA |
| --- | --- | --- |
| `up arrow` (`pulse_assets`, 512x128) | `(127, 127, 127, 127)` | `(127, 127, 127, 15)` |
| `down arrow` | `(127, 127, 127, 127)` | `(127, 127, 127, 15)` |
| `honey` counter glyphs | `(127, 127, 127, 127)` | `(127, 127, 127, 15)` |

All under `ALPHA 0x44`. Only the confirming half changes. Comparing the 2D quads above the ticker, dumps with
and without a hold have the same count at the same positions, so **no text is added**; the only quads whose state
differs are the ones above. `15` of 128 is the `0x1f` of [the dim `skin` arrows](#the-dim-skin-arrows). The
change lands in one frame with no fade (screenshots a frame apart). Confidence **90** (a runtime reading in one
binary, repeated over two boots and both pads).

To rerun: `pcsx2-drive.py boot --two-pads`, load the saved split page (below), confirm with `press --pad 1 cross`,
`pcsx2-drive.py gsdump`, `zstd -d` the dump, then `scripts/pcsx2-gsdump.py frame.gs --draw N`. State group 13 holds
the upper half's arrows, 14 its counter, 37 and 38 the lower half's; each repeats 80 groups later per pass.

Ours draws the same three at `0x1f` (`picker::body`, `DIM_ALPHA`), on the PS2 page and on the borrowed PSP one,
and no `READY`. Peak grey on the live page against the original's frame, both at 1280x720: arrows 31 against 29,
counter 32 against 27. Pinned by
`oag_ui_screens::picker::split::tests::a_confirmed_half_greys_its_arrows_and_counter_and_writes_nothing`.

**What the buttons do to a hold (PS2 original, one boot):**

| Press | Original |
| --- | --- |
| cross again on a held half, either pad | un-holds it, arrows white |
| triangle on pad 1, its half held or not | leaves to Track Select |
| triangle on pad 2, its half held or not | nothing (the game's pad block reads the press) |
| down on a held half | nothing |

Confidence **75** (screenshots, one boot). The state used for these loads, two ports connected on the split
page, is `data/saves/pulse-ps2/menu/split-ship-select-two-pads-pcsx2-2.9.148.p2s`.

**What this build does (rule 2026-12-01): the button Back is on decides**, the player's
`controls.menu_back` resolved against the title and pressing (`oag_title::Title::menu_buttons`):

| Press | Back on the triangle (the table above) | Back on the circle (derived from [HD and Omega](#hds-and-omegas-split-ship-select-measured-2026-12-01)) |
| --- | --- | --- |
| cross on a held half, either seat | takes that hold back | nothing |
| first seat's Back | leaves to Track Select, held or not | takes a hold back, whoever's it is; with none, leaves |
| second seat's Back | nothing | takes a hold back, whoever's it is; with none, nothing |

`original` resolves to the triangle on Pulse PS2 and to the **circle on the PSP's borrowed page**, so the PSP takes the circle column under
`original` (**decision, 2026-12-01**). The circle
column is **derived, not measured on a shared page**: no original has a circle-back shared page. A hold maps to
HD's "Player 1 has confirmed and Player 2's screen is up". Nothing here plays a sound for a press that does
nothing, and Start does not take a hold back (**chosen**). The pointer's secondary button on the shared page is
the first seat's Back wherever it lands, and a click on a held half's panel or craft is its cross (**chosen**).
Tests: `crates/game/tests/drive_ground_truth/split_ship.rs`.

**Cross-title.** HD: **checked, differs** - one screen per seat, no shared page and no held half, measured
below. Omega: **checked, differs, the same way as HD**, measured below, **ported** as the one-per-seat flow
(`data09` authors the same three screens; `oag-omega` names them `team_select`; see
[split-screen.md](../rendering/split-screen.md) for what Omega's screen still lacks). 2048: **borrows** the
one-per-seat flow, its screens unread, chosen. Pure: authors no split screen
(`docs/formats/race-setup.md`), so it takes the one-per-seat order, chosen. PSP Pulse: authors none either and
**borrows the PS2's page for two seats** (above); three seats and more take the one-per-seat order.

#### HD's and Omega's split Ship Select, measured (2026-12-01)

HD/Fury (`BCES00664`) on RPCS3 with two evdev pads, `NUMBER OF PLAYERS = 2` on RACEBOX, walked to Track Select
and on; the destination is `TTY.log`'s `Switching Screen` line, each press also screenshotted. The two screens
are `Team Selection Player 1` and `Team Selection Player 2` (titled `SHIP SELECT - PLAYER 1`/`2`). Predictions
were written first and held except for the "which pad acts" row. Omega is the `wipeout_pc` native port, the two
players from its pad file, the result read from each shot (the port logs no screen name).

| Screen | Press | HD/Fury | Omega |
| --- | --- | --- | --- |
| Player 1 | pad 1 cross | to Player 2 | to Player 2 |
| Player 1 | pad 1 circle | to Track Select | to Track Select |
| Player 1 | pad 1 triangle | nothing | nothing |
| Player 1 | pad 2 cross, circle or triangle | nothing | nothing |
| Player 2 | pad 2 cross | launches | launches |
| Player 2 | pad 2 circle | **to Player 1** | **to Player 1** |
| Player 2 | pad 1 circle | **to Player 1** | **to Player 1** |
| Player 2 | pad 1 cross | nothing | nothing |
| Player 2 | pad 1 or pad 2 triangle | nothing | nothing |

Only the screen's own pad moves its list (pad 2's d-pad on Player 1 and pad 1's on Player 2 leave the craft as
it was). The XML names it: `TeamRedirectBack InputPad="1"` and `TeamRedirectBack0 InputPad="0"` on Player 2,
under the comment "p1 can also back out of this screen". Confidence **85** for HD (two full boots, a third
agreeing on its part; a screen-name log rather than a read of the dispatch). Omega **70** (one boot).
Not measured: Start on either screen, and what Track Select does with pad 2. Seen once on HD (third boot) and
not explained: after pad 1 backed from Player 1 to Track Select, cross switched no screen on repeated presses
over about 45 s, and went through again after a circle press.

**This build, one-per-seat flow:** a later seat's screen hears the first seat's Back as well as its own,
which takes it to the seat before. Pure and 2048 get this on two seats as **inherited from HD**, not
measured on either; with three seats or more it is **chosen**. Back on the first seat's screen
goes to Track Select and a screen reads no other device, as the originals do.

To rerun: `scripts/emu-env.sh <lane> <display> <gdb-port>` with `OAG_PAD_SEAT=N`, add a `Player 2 Input` block
naming `<pad>b` to the private `oag.yml`, then `scripts/rpcs3-hd-split-pads.py` (HD) and
`scripts/wipeout-pc-omega-split.py` (Omega).

## The flow

`RACE` page `START` -> Track Select -> Ship Select -> the race. The same
three pages Pulse walks (`Single Player` -> `Track Creation` -> `Team
Selection`), **and the RACE page has the rows `Single Player` has**: on a
title that authors these screens its TEAM, VARIANT and TRACK rows are
dropped (`oag_ui::menu::Definition::drop_rows_picked_on_screen`), since
every one of the three is picked on the screens with its preview, its
ratings and its livery. Each picker writes the setting the row used to, so
the circuit picked is the one the race loads and the one RECORDS looks up.
A stored circuit the mode's list does not hold - a race circuit after MODE
moved to Zone - lands the screen on its first entry and writes that, so a
confirm without moving launches what is on screen. **Zone goes through Ship
Select too** (2026-10-26): the team is the one the race and its loyalty credit
use, and on Pulse the paint on the shared Zone hull. The original's
`Team Selection` runs in Zone with the livery cycler replaced by a fixed `Zone`
label and the four rating bars forced to 10
(`docs/ghidra/functions/psp-pulse-usa/zone-mode.md`); the screen draws both, the
preview is the team's own `Zone_FE.vex`, and the label has no arrows to press. On HD/Fury and Omega, whose Zone craft is one shared hull, the preview is that hull in the picked team's `zoneship_<x>` livery, by the decision the race's hull build takes (`oag_livery::zone_livery::swap`; `docs/ghidra/functions/ps3-hdfury-eu/zone-craft.md`, "Ship Select preview").
**Detonator takes the same rule** (2026-11-27): which hull, paint and skin row Ship Select
shows is the race's own question, `oag_livery::entry::own_craft`, so a mode that flies its own
craft previews it under a fixed label and any other previews the team's. Pulse's Detonator
(this project's) previews `Zone_FE.vex`; HD/Fury and Omega preview the Detonator hull in the
team's livery. The four rating bars stay the team's in Detonator: forced bars are Zone's
reading only. What the original HD loads on that screen in Detonator is unread; its fit has a
Detonator box
([team-selection-model.md](../ghidra/functions/ps3-hdfury-eu/team-selection-model.md), "The
fit"), so drawing the race's hull is confidence 70.
`oag_title::ZoneTeamStep` is the per-title answer: Pure's own chain has no team
step in Zone and keeps skipping it. HD/Fury, 2048 and Omega were not read in Zone; they take Pulse's
rule without the ratings (2026-10-26: the team matters for loyalty). Back from Track Select is the RACE
page; back from Ship Select is Track Select. A title that authors neither
screen (`oag_title::FrontEnd::race_box` is `None` - Pure, HD, 2048 today)
keeps all three rows and launches from `START` as before.

## Open

- ~~The cards' arrival transition, and the `Mode3D` pose of the outline -
  both authored in the circuit's `screen.xml` and read, neither acted
  on.~~ **2026-09-28: both halves are closed.** The transition - see "The
  cards fade in on the original, and now here too" above and
  [race-box-screens.md](../ghidra/functions/psp-pulse-usa/race-box-screens.md#leftlayers-own-transition-attribute-is-a-fade-duration).
  The `Mode3D` pose - see the new paragraph above and
  [race-box-screens.md](../ghidra/functions/psp-pulse-usa/race-box-screens.md#mode3ds-own-fixed-camera-and-the-child-models-own-pose-2026-09-28):
  the outline is now framed by the disc's own fixed camera
  (`oag_raceplay::ship_select::show::mode3d_view_projection`), with the rotation
  composition order left open; the PS2's `Origin` is settled by
  [mode3d.md](../ghidra/functions/ps2-pulse-eu/mode3d.md) (2026-10-29).
- ~~The PS2 screens are captured headlessly against the PSP's live capture
  only: no PCSX2 walk of the PS2's own race box exists yet~~ **2026-09-27:
  walked.** `pulse-ps2-eu.chd` on PCSX2 (`SCES-54748`), `RACEBOX` -> `TRACK
  SELECT` -> `SHIP SELECT`, English (the profile the memory card already
  carried at this walk's start; see the PS2 layout thread for why French
  was not used here). Both screens read Talon's Junction White (1/3) and
  Assegai/Classic (1/12) with `Speed 8 / Thrust 8 / Handling 9 / Shield 7` -
  digit for digit what `--menu-page track-select`/`ship-select` draws on the
  same source. No card-size or `0`-set placement bug found: the two screens
  match. Captures: `pcsx2-track-select.png`,
  `pcsx2-ship-select.png` against `ours-track-select.png`/`ours-ship-select.png`
  in the same directory.
- ~~Which curve the original's `Distance(m)` sums~~ - none: it prints the authored `<Physical Length>` (closed 2026-10-29, above).
- The `Loyalty` counter, once anything keeps one.
- ~~The `Track Help` / `Team Help` overlays~~ **drawn** (`docs/ui/back-and-help.md`, "The pickers' Help
  overlays"); `Pre Race Music Select` (a `MusicList`, not a Help overlay) and `Tournament Help` (no
  `Tournament C` screen model) are still read and not drawn, and Team Help draws `MSC_TEAMDES_ASS` for
  every team as authored.
- The outline's glow.
- The `small` face: the footer's `Help` / `Music playlist` prompts are
  authored in it and drawn in the menu face scaled by 17/22, since that face
  is not loaded for the menus.

## HD hull framing: a stray vertex

HD's `ship.vex` carries one chunk with a stray vertex hundreds of units from the
craft (checked 2026-10-08 on `Assegai`: a bound of 257 against a hull some 13
units long), so the bounding sphere draws the craft as a speck. `frame_hull`
(`crates/game/src/preview.rs`) frames from the 1st-to-99th percentile box of the
vertex positions instead.
