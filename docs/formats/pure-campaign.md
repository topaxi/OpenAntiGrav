# Wipeout Pure's campaign

**Status: read and built (2026-10-12), walked the way the disc authors it
(2026-10-12, `pure-campaign-authored`).** The main menu's top row on a Pure source
is **SINGLE PLAYER**, and it opens the disc's own chain of one-choice screens (mode,
class, league or tournament, circuit, team); the last screen before the team names an
event, which launches as a race, its medal is recorded in the profile, and the gates on
tournaments, leagues, circuits, Zone circuits and two teams read those medals. The
chain's order is read off the screens' own redirects (`oag_tables::pure_flow`), the
events are `oag_tables::pure_campaign`'s, the state machine is
`oag_raceplay::campaign::pure_chain`, the screen is `oag_ui_screens::pure_chain`, and the
code that judges a result is [`campaign.md`](../ghidra/functions/psp-pure-usa/campaign.md).
An earlier build (same day) offered the events as one chosen list panel from a
`RACE CAMPAIGN` row; that panel is gone.

Pure's campaign is **a list of events, not a grid**. Pulse and HD author grids of cells; Pure
authors no `grid_NN.xml` at all. What the disc carries is two files, identical on the
EU and USA pressings (`pure_campaign_ground_truth`):

| File | Holds |
| --- | --- |
| `Data\Plugins\PI001\Definition.xml` (`Data.wad`) | 16 `PI_Track` (type `Race` 8, `Classic` 4, `Zone` 4), 3 `PI_League`, 4 `PI_Tournament`, 11 `PI_Team`, and the 17 `<Unlock>` rows that gate them |
| `<location>\stats.xml` per circuit (`FEData.wad`) | `RaceTimes` (a gold time per class, plus `Silver` and `Bronze` offsets), `ZoneMedals` (three counts), and `AIStats` |

`oag-wad cat <image>:PSP_GAME/USRDIR/Data.wad 'Data\Plugins\PI001\Definition.xml'`
prints the first. The 16 circuits' `stats.xml` all resolve at `<location>\stats.xml`
in `FEData.wad`; no circuit ships a `stats_reversed.xml`.

## What an event is

Per class there are 32 events, in this order (the order the front end offers the
modes): four **tournaments** (Alpha, Beta, Classic, Championship, which the language
table names Ascension), twelve **single races** (the three leagues' circuits), twelve
**time trials** (the same circuits) and four **Zone** circuits. Zone has no class, so
its four events repeat in every class's list and are one event each in the store. 160
events across the five classes, every one of which plans a race and names a circuit
that is on the disc (`pure_chain_walk_ground_truth`).

Each is an `oag_tables::race_campaign::Cell`, the type Pulse's grids are made of, so
the launch, the medal evaluation and the record are the campaign's own. The cell's
targets are the executable's law over the disc's figures:

| Event | Targets (what `Cell::evaluate_medal` compares) |
| --- | --- |
| Single race | place 1, 2, 3: gold, silver, bronze |
| Tournament | final standings rank 1, 2, 3, after every circuit, on the shared points table (8, 6, 5, 4, 3, 2, 1, 0) |
| Time trial | centiseconds: `RaceTimes[class]`, `+ Silver`, `+ Bronze` (seconds, times 100) |
| Zone | zone count, highest first: `ZoneMedals` gold, silver, bronze |

## Unlocks

Seventeen `<Unlock>` rows in three shapes, all read and evaluated
(`oag_tables::pure_campaign::Unlock::met`); a row passes when every condition it
names does:

| Row | Gates | Passes when |
| --- | --- | --- |
| `MedalCount="10"`, `25`, `40`, `60` | the four Classic circuits; the Classic league (10) and tournament (60) | the profile holds at least that many **golds** ([below](#medalcount-counts-golds); this build counts golds only too) |
| `MedalCount="70"` | the `Medievil` team | the same |
| `Track="Zone 1" medal="bronze"`, and `Zone 2` silver, `Zone 3` gold | Zone 2, 3, 4 | the Zone event on that circuit holds that medal or better (the law reads more: [a `Track` row](../ghidra/functions/psp-pure-usa/campaign.md#a-track-row-0x088b4dcc)) |
| `Track="Zone N" medal="Gold"`, N = 1..4 | the `Zone` team | all four |
| `Tournament="Alpha" class="asSelected" medal="Any"` | the Beta league and tournament; Beta (tournament) opens the Championship | any medal in that tournament **at the class being played** |

Two things the file does that a reader keyed on name would get wrong, both pinned by
the ground truth: a league and a tournament of one name carry different gates
(`Classic` is 10 as a league, 60 as a tournament), and `medal` is cased `bronze`,
`Gold` and `Any` in one file. A single race or a time trial on a circuit is gated by
its own rows **and** its league's.

A gated event is not listed until it opens (the original lists none it has not opened);
the Team Selection screen drops a gated team the same way.

### The race box

The race page's own screens answer to the same rows (2026-12-15, `oag_game::unlock`). The
circuit list is `Track Selection`'s (`PureCampaign::circuit_open`: the circuit's own rows and
its leagues', at the class being raced) and the Zone list is `Zone Track Selection`'s.

**A locked circuit is listed, dimmed, with one line on what opens it** (2026-12-28, a project
decision: the original lists none it has not opened). Its name and preview are dimmed, the line
is the unmet `<Unlock>` row's own values in `OAG_LOCK_*` words (`campaign::lock_line`; where
several `MedalCount` rows are unmet, the highest), a confirm does nothing, and neither a stored
pick nor Next Race stands on it. Pulse's Track Select does the same off `<Unlock Grid>` and the
grid's `RequiredPoints`. HD, 2048 and Omega gate no circuit. The campaign's own selection
screens below still list only what is open. It lists the `Race` and the `Classic` circuits
(`RaceDefaults::circuit_kinds`), so a fully opened profile sees every one. The SPEED CLASS row
offers only the classes [the class gate](#the-class-gate) opens, `VECTOR` included
([`menus.md`](../architecture/menus.md), "SPEED CLASS"), and a stored class that is not
offered races the row's first. A fresh profile therefore gets the Alpha and pack circuits,
`Zone 1`, `VECTOR` and `VENOM`. Ground truth: `pure_chain_walk_ground_truth`
(`the_race_box_offers_a_fresh_profile_alpha_and_the_first_zone_circuit`, both pressings).
The original has no separate race box (its `Single Player` chain is the whole of it); its
fresh-profile rows are [captured above](#the-chain). RACE REMIX's lists are not gated.

`--unlock-all` lifts every gate
(ours). The original has a dev byte that lifts every gate too
(`*(*0x08b17794 + 0x381)`, [campaign.md](../ghidra/functions/psp-pure-usa/campaign.md), "Definition_IsUnlocked"); it is how the Beta and Classic circuits were reached for the compare pairs.

## The packs

A downloadable pack's manifest (entry 0 of its `pi.wad`) declares `PI_Track`, `PI_League`,
`PI_Tournament` and `PI_Team` rows in the disc file's own schema, so the chain appends them to
the disc's (`Definition::extend_with`; a disc entry wins a name). With the seven packs under
`data/dlc`: the leagues **Delta, Gamma and Omega** (no `<Unlock>`, so a fresh profile's `League
Selection` lists Alpha, Delta, Gamma, Omega) with four circuits each, the tournaments **Delta,
Gamma, Omega** and Gamma's **Descension** (twelve circuits), and eight teams. Every pack
tournament's gate is per circuit, `<Unlock track="Iridia" class="asSelected" medal="Any">`: a
medal in that circuit's race or time trial at the class being played
([the law](../ghidra/functions/psp-pure-usa/campaign.md#a-track-row-0x088b4dcc), confidence 88,
static only, not walked with medals on a running original). So a fresh profile's `Tournament
Selection` lists Alpha alone.

**Strings.** A pack item with a `location` keeps its own `stringtable.xml` there, an inline
`StringTable` whose entries are sectioned by `Language` (English, French, German, Italian,
Spanish, some Japanese): a team's name and `Text->Team Selection->Team->NAME` line, a league's
and tournament's `Text->League Selection->...` and `Text->Tournament Selection->...` blurb, a
circuit's name. The disc ships no such file beside its own teams; the executable formats
`%s\stringtable.xml` (both pressings, static; its caller was not read; confidence 75). This
build reads them for every pack team, circuit, league and tournament
(`oag_title::Title::pack_string_table`, `boot::pack_strings`), the disc's table winning a
collision. Skins' tables are left out: skins are not modelled and reuse team folder names.

A pack team's strings key on its `PI_Team` **name** (`123KlanShip`, `CardboyShip`,
`TurboWeevil`, `Puma 1`), not its ship folder (`123Klan`, `Cardboy`, `Burgerman`, `Puma_01`),
and the folder `123Klan` is also a pack circuit's name. The disc's own English table keys on
the name too (`ID="AG Systems"`, folder `AG_Systems`), so Pure's teams are looked up by name
first. The pack strings read `KLOR`, `CardRacer` and `TurboWeevel`, and the screens upper-case
them.

`medal_count` (the `MedalCount` gates) counts golds on pack circuits too, following
`Profile_CountGolds`'s walk of every circuit record; not measured with packs mounted.

## The chain

Read off `Skin.xml` (`Main Menu`, `Single Player`) and `Selection_Definition.xml`
(`Class Selection`, `League Selection`, `Tournament Selection`, `Track Selection`,
`Zone Track Selection`, `Team Selection`), identical on the EU and USA pressings (`pure_flow_ground_truth`; the one difference is `Main Menu` itself: the USA disc has no `Teasers` row, `main_menu_ground_truth.rs`)
(`pure_flow_ground_truth`):

| Screen | Offers | Goes to |
| --- | --- | --- |
| `Main Menu` | Single Player, Multiplayer, Profile, On Line, Teasers | `Single Player` on the first |
| `Single Player` | Arcade (the disc's English "Single Race"), Tournament, Time Trial, Zone, Free Play | Arcade, Tournament, Time Trial and Free Play: `Class Selection`; Zone: `Zone Track Selection` |
| `Class Selection` | Vector, Venom, Flash, Rapier, Phantom | Tournament: `Tournament Selection`; every other mode: `League Selection` |
| `League Selection` | the three leagues | `Track Selection` |
| `Tournament Selection` | the four tournaments | `Team Selection` |
| `Track Selection` | the league's circuits | `Team Selection` (its back goes to `League Selection`) |
| `Zone Track Selection` | the four Zone circuits | `Launch Game`: no class, league or team |
| `Team Selection` | the teams | `Launch Game` |

Multiplayer branches in the same redirects (`Multiplayer Redirect`, `Network Check`)
are not followed. The Zone events are one each in the store, so Zone asks no class.

**What the original shows, captured on PPSSPP (fresh profile, 2026-10-12, `pure-psp-eu.chd`).**
Every screen is drawn on the white skin with the title pink at top left, the rows below it
**18 grid lines apart** (36 px in a 2x window, `FlowFiles::row_pitch`), the selected row in
the darker blue, an amber help line, and a `Confirm` / `Back` bar. Gated entries are
**not listed**, they are not drawn locked: `Class Selection` offers Vector and Venom (with the
class's stat graph on the right), `League Selection` and `Tournament Selection` offer Alpha
alone (with the league's emblem and its four circuits on the right), `Track Selection` lists
the four Alpha circuits (a map of the highlighted one, its race and lap record, length and
height), and `Team Selection` lists eight teams (Feisar to Harimau) with its four ratings.
**This build lists what the profile has opened and nothing else** (`Chain::view`), draws the rows
on the skin as Pure's own menu pages are drawn (the same frame, title and selected ink,
`oag_ui_screens::pure_chain::draw_list`), draws the right-hand art the disc authors for the focused row
([below](#the-art-on-the-right-hand-side)) and draws the help line settled, not typed in (the disc's `Text->SCREEN->ITEM->VALUE` string, [`compare-page.md`](../tools/compare-page.md), "Menu pairs: Wipeout Pulse and Wipeout Pure"). Chosen, not measured: the medal word and its inks at a row's right
edge, the context line (`SINGLE RACE - VENOM - ALPHA`) between the title and the first row,
and (not captured) what `Zone Track Selection` hides on a fresh profile: Zone 2, 3 and 4
are gated by medals and are hidden by the same rule. `Team Selection` is the race box's own
screen (`oag_ui_screens::picker`), with the disc's two gated teams dropped until they open;
a fresh profile there lists the original's eight (Feisar to Harimau), the roster's ten less `Zone` and `Medievil`
(`pure_list::locked_teams_on`, shared by the live screen and `--menu-page ship-select`; 2026-10-29). The 16 and 17 teams the pair once showed were
the seven DLC teams of the maintainer's `data/dlc` plus those two gated ones, not a gate in the original's code.

**The modes.** Arcade is a single race, Tournament a tournament, Time Trial the time
trial and Zone a Zone event: each ends in one `Cell` (the tables above) that the
campaign's own launch plays and records. **Free Play** is the one mode that is not a
medal event: the disc names it and a "Free play session results" string and no medal law
reaches it, so this build races the chosen circuit and class as a single race whose cell
cannot award a medal (`oag_tables::pure_campaign::free_play_event`, targets 0/0/0) and is
never written to `[[campaign]]` (chosen, not measured). `Team Selection`'s Back returns to the
screen that picked the event; a race's end is below ("After a race").

## The art on the right-hand side

Each chain screen's picture is read off the disc and drawn beside the rows, following the
cursor (pad and pointer): `oag_raceplay::campaign::pure_art` reads it, `Chain::art_key` names
it, the focused row decides which. **A census of every definition file Pure's `Skin.xml`
loads** (`Selection`, `Teaser`, `Options`, `Multiplayer`, `RecordGrid`, `Controls`, `Stats`,
`StartProfile`, `Demo`, `InGame`, plus `Skin.xml` itself; `Credits` and `Online` are localised and were not read) found a texture on the right-hand side in only these places:

| Screen | What it shows | Authored in | Drawn here |
| --- | --- | --- | --- |
| Main Menu, Single Player | **nothing** (PPSSPP capture; the top-right mark is the frame's) | - | nothing |
| Class Selection | the class's stat graph: `class_background.mip` at (250, 54) tinted `DesignColor2`, then `classgraph.mip` (`DesignColor`), `<class>graph3.mip` (`CrosshatchColor`) and `<class>graph2.mip` (`GraphColor`) at (252, 47), one `<Watch watch="Class" value="Vector">` per class | `Selection_Definition.xml` | yes |
| League Selection, Tournament Selection | the league's emblem, `Data\Tournaments\<name>\Images\<name>league.mip` at (246, 45) tinted `AlphaColor`/`BetaColor`/`ClassicColor`/`ChampionshipColor`; the same entry serves both screens | the entry's own `screen.xml`, named by `PI_League`/`PI_Tournament` `location` | yes |
| Track Selection, Zone Track Selection | the circuit's map (`Track_1`..`Track_3.mip`, two seconds each, in the slideshow `Team Selection` already plays) and its record panel | the circuit's `screen.xml` (`screen_z.xml` in Zone mode), named by `PI_Track` `location` | yes |
| Team Selection | the craft's still and its four ratings | the ship's `screen.xml` | the race box's picker, unchanged |
| Show Teasers | one of three 248x140 teaser stills at (220, 55) in a rule box, a `<Watch watch="Teaser">` per row | `Teaser_Definition.xml` | **no screen**: the main menu has no Teasers row here (`docs/architecture/menus.md`) |
| Options, Records, Controls, Stats, Profile, Multiplayer | none (only rules, scroll arrows and the tab bars) | - | nothing |

**`<Watch>` is a conditional group.** `watch` names a front-end global, `value` what it has
to hold: the global is the focused row of the `<Menu global="Class">`, the value an entry's
disc idstring (`Vector`, not the localised label). `oag_ui::screen::Screen::watches` holds
them; the reader keeps the images they contain. `enabletransition` and `transition` (Phantom's
spelling) are read as the seconds the picture takes to fade in, **chosen, not measured**;
which of fade or wipe the original does is unmeasured. Paint order is the file's.

**The panel's placeholders are the engine's to fill.** The circuit files author `Race Record`
and `Lap Record` as `00' 00' 00` and the Zone panel's counters as `00`, then name
`<DisplayRecords track="...">`. PPSSPP on a fresh profile (2026-10-12, `pure-psp-eu.chd`)
reads `0.00.00` and `0.00.00` for the two records, `25`, `20`, `15` for Zone's gold,
silver and bronze (the circuit's `<ZoneMedals>`, equal in `stats.xml` on both pressings), and
`0` for `Best Zone` and `Best Score`. `oag_raceplay::campaign::pure_art::Fills` writes those:
a record is `oag_hud::format_lap_time` of the profile's quickest finished race and quickest lap
on that circuit, **chosen, not measured** (any mode and class: which rows the original reads
was not captured), and `Best Zone`/`Best Score` are the highest of the circuit's stored Zone
results as bare numbers (how the original words a stored one is not captured). Compared by eye at 960x544 against the same screens on PPSSPP
(software renderer), the class graph, the emblem, the map and the panel sit where the original's
do; the tests pin the authored positions on both pressings.

**Open, in the same capture.** The panel's labels and the help line are set in Pure's `Scroll`
and `Stats` roles, which both resolve to `LTe50325.fnt` (`PI000`'s `<Font>` blocks); this build
draws them in the menu face, so they are larger than the original's and crowd at the panel's
columns. The renderer's third glyph slot is unused on Pure and is where that face goes; the
same face is the `Confirm`/`Back` legend's. Its `Back` glyph resolves since 2026-10-29: the skin's `Back button` is the string table's `Back Button`
(`Ϊ`, the triangle), found case-folded; the legend used to draw the id as `BACK BUTTON` over `Back`.

## The class gate

A fresh profile's `Class Selection` lists **Vector and Venom** only; the menu authors all five and code
hides the rest. **Flash opens on any medal (gold, silver or bronze) in the `Championship` tournament (the
language table's Ascension) at Venom, Rapier on one at Flash, Phantom on one at Rapier** (confidence 95):
`ClassSelection_Build` (`0x0894b0f0`) adds class `i` when `i < 2` or the profile's `Championship` record
holds a medal at class `i - 1`, and nothing else is read. Confirmed live on PPSSPP, 2026-12-08: bronze
written at Venom into the Alpha and Beta records left the list at Vector and Venom; the same written into
the Championship record added Flash, and so on up to Phantom
([campaign.md](../ghidra/functions/psp-pure-usa/campaign.md), "The class gate"). Since the disc's rows
gate Beta on an Alpha medal and the Championship on a Beta medal at the class being played, a class
opens after Alpha, Beta and the Championship at the class before it.

This build wires the rule: `oag_title::Campaign::classes_at_start` is a `ClassGate` (Vector and Venom at
the start, `opened_by: "Championship"`), and `Chain::classes_offered` opens each later class on any medal
at the class before in that tournament (**measured**). `--unlock-all` offers all five. The EU pressing's
`Class Selection` build carries the same test (static).

**An existing profile.** Medals are stored per event and class, so nothing is migrated. A profile that
opened Flash, Rapier or Phantom through an Alpha or Beta medal sees them hidden again until its
Championship record holds a medal at the class before; the stored medals stay and still show in their
lists. A profile that cleared the Championship at each class sees no change.

### What the original reveals after a race

`Show Unlocks` (the screen `Kill Game` redirects to) is built by `ShowUnlocks_Build` (`0x089516b8`) from
what changed since the race was set up, one `CONGRATULATIONS!` / `YOU HAVE UNLOCKED:` page per entry, each
left by Confirm, then `Main Menu`. A pause-menu Quit passes through it too. The entries, in order:

| Entry (`0x08ab4a0c`) | When |
| --- | --- |
| `Unlock Billboard`, `League`, `Music`, `Skin`, `Team`, `Tournament`, `Track` | a definition of that kind whose `<Unlock>` gate now passes and did not before the race, and which has a `PID`; the page names it |
| `Unlock Liveries` | `Championship` now holds a medal at Flash, and did not before |
| `Unlock Flash Class`, `Rapier`, `Phantom` | `Championship` now holds a medal at the class just raced (Venom, Flash, Rapier), and did not before |

Confidence 92: decompiled, and seen live for a class (`FLASH CLASS`), a league (`CLASSIC LEAGUE`) and a
track (`KARBONIS TRACK`, on the same quit as the league, league first); a definition page reads its
name and its kind. The livery entry is decompiled only. A second reader agrees on liveries: a front-end build
(`0x08952504`) hides an entry unless `Championship` holds a medal at Flash (confidence 60, which entry was
not read).

### What this build shows (`Show Unlocks`)

The profile as a race is set up is kept (`Session::unlock_before`, taken on every Pure launch and
relaunch, the `Unlocks_SnapshotBeforeRace` moment). However the player leaves the race (the pause
menu's Quit, the end screens' `Return To Main Menu` or `Quit Tournament`, Escape on them), one
`Session::leave_race` compares that profile with the one now
(`oag_raceplay::campaign::pure_unlocks::opened_since`), and the pages run over the main menu before it
takes input: one `Congratulations!` / `You Have Unlocked:` page per entry on the disc's own `Show
Unlocks Root` (`Skin.xml`: the `unlocked_screen.mip` picture, the three texts, the `Confirm`
legend), left by Confirm, Start, Back or a click (Back doing what Confirm does is **chosen**: the
screen authors no other way out). In ordinary play a Quit finds nothing new, because a quit race
records no medal; the path is exercised by writing a medal mid-race, as the original's was
(`campaign_cursor_ground_truth::pure_chain::quitting_a_race_shows_what_it_opened_before_the_main_menu`,
`--drive`'s `medal` step).

| Entry | Worded by the disc's string |
| --- | --- |
| league, team, tournament, track | `Unlock League`, `Team`, `Tournament`, `Track`: `%s League` with the definition's name |
| `Unlock Liveries` | `New Ship Liveries` |
| `Unlock Flash Class`, `Rapier`, `Phantom` | `Flash Class`, `Rapier Class`, `Phantom Class` |

Order is the original's: definitions by kind (league, team, tournament, track) in the file's order,
then the liveries, then the class. Ground truth: `pure_chain_walk_ground_truth`,
`the_tenth_gold_reveals_the_classic_league_then_its_first_circuit` (the tenth gold lists `Classic
League`, then `Karbonis Track`; nine do not; a silver does not; a Venom Championship medal lists `Flash
Class`; the screen reads off the disc). `--menu-page pure-unlocks[:N]` stills page N of a sample reveal.

What is not wired (confidence in the law is 92, the gaps are wiring): a billboard, music or skin
entry (`Definition.xml` is read for leagues, teams, tournaments and tracks only; no definition of
the others is modelled); the `PID` filter (the shipped `Definition.xml` carries no `PID`
attribute, so every definition counts, which matches the league and the track seen live); `Race
Again` and `Next Race`, which pass through no reveal (**chosen**, not walked).
The `Title` face of the page's headline draws in the face the disc names, and the `Confirm` glyph is the
disc's. **Pure's `Show Unlocks` on a USA-and-EU check**: the screen lives in `Skin.xml`, which both
pressings carry; the still was drawn off the EU image.

### `MedalCount` counts golds

The `MedalCount` rows (the Classic circuits, league and tournament, the `Medievil` team) compare against
the number of **golds** the profile holds over every tournament and circuit record, one per `(event,
class)` (`Profile_CountGolds`, `0x088b25e0`, confidence 92). Silver and bronze do not count, and
a replay cannot raise it. Confirmed live 2026-12-08: twelve silvers and then nine golds left Classic
hidden; the tenth gold, written mid-race, revealed the Classic league and Karbonis. This build counts golds only, one per event and class
(`PureCampaign::medal_count`, measured): a profile whose Classic or Medievil opened on silvers or
bronzes sees them hidden again until its tenth (or the row's) gold; stored medals are untouched.

## The cursor

**The original keeps no position in the chain (confidence 90).** Walked on PPSSPP v1.20.4,
software renderer, 2026-12-03, screenshots at 960x544, a profile created and saved on the
stick:

| Case | What was walked | What the original showed |
| --- | --- | --- |
| Fresh profile (`pure-psp-eu.chd`) | Tournament, Venom, Alpha, `Team Selection`, Back to `Main Menu`; Single Race, Vector, Alpha, Chenghou Project, `Team Selection`, Back; Zone, `Pro Tozo` | `Main Menu` opens `Single Player` on its first row. Each Back (triangle) goes **one screen**: `Team Selection` to `Track` or `Tournament Selection`, then `League`, `Class`, `Single Player`, `Main Menu`. **Every screen arrives on its first row**, on Back too: after choosing Venom, Back to `Class Selection` shows Vector; after choosing Tournament, Back shows Single Race; after Chenghou Project, Back from `Team Selection` shows Vineta K. Zone goes from its circuit straight into the race (no class, league or team) |
| After a race, same boot (EU and USA) | Zone and Tournament left by the pause menu's Quit; a Tournament leg finished (the craft destroyed under Autopilot) then `Quit Tournament`; a Single Race finished the same way then `Return To Main Menu` | Every one lands on `Main Menu`; `Single Player` then opens on its first row |
| After a reboot (EU save from the profile's creation; USA save autosaved after the tournament leg) | `LOAD`, then `Single Player`, then `Class Selection` | First row on both |

`Team Selection` rests on its first row too (read once, USA: Auricom picked and raced, the
race quit, `Team Selection` reopened on Feisar). **This build keeps the team**, as every other
title's Ship Select does (`oag_game::settings::Race::opening_team`,
`settings::race::tests::pure_opens_team_selection_on_feisar_until_a_team_is_picked`); that is
a choice of 2026-12-03.

This build matches the rest: every chain screen arrives on its first row, Back is one screen,
`SINGLE PLAYER` opens on the mode screen with no position kept across openings or launches,
and `Team Selection`'s Back lands on the screen that picked the event
(`campaign_cursor_ground_truth::pure_chain`, one test per case). Every chain screen's footer
draws `Confirm` and `Back`, as the original's does (none authors `NavigationButtons`), though
here the chain stands over the main page; the `Back` hint is a click and touch target, and
the secondary button, Escape and a phone's system Back do the same.

## After a race

**The original lands on `Main Menu` (confidence 85)**, whatever ended the race (above). A
finished Single Race first autosaves and offers `Return To Main Menu` (selected), `Race
Again` and `Next Race`; a finished Tournament leg shows the leg's table and the standings,
autosaves, and offers `Next Race` (selected) and `Quit Tournament`. This build draws Pure's own screens
(`oag_title::EndRaceDialect::Pure`, `oag_ui_screens::endrace::pure`, `oag_game::endrace::pure`).

**The disc ships no `EndRace_Definition.xml` for Pure.** The screens are the `Race End *` chain
nested under `EndRace BoxArea` in `Data\Plugins\PI001\GUI\InGame_Definition.xml` (read on the EU pressing; the USA
pressing's copy is byte-identical, 44,212 bytes both, compared with `just wad cat` on 2026-12-08), on the PSP's 480x272 grid: `Race End Results` (a lap table, `Line N Root`/
`Line N`/`Line N Ext` for five laps and a `Total` row, a trophy panel with its corner brackets, an
`Enter Tag` entry), `Race End Zone Results`, `Race End All Player Results` (the field's `Total Time`
and `Fastest Lap`), `Race End Race Standing`, `Race End Tournament Standing`, `Race End End
Tournament` (`Congratulations`, the medal, the trophy), `Race End Save Ghost`, `Race End Save`
(`Profile autosaved`) and `Race End Proceed`. The `SkipTarget`/`Redirect` gotos give the order; the
two `Proceed Menu`s (on `Tournament Standing` and `Proceed`, `allocate="4"`) author no entries, so
their rows are filled by code. The words are the string table's: `Return to Main Menu`, `Race
again`, `Next Race`, `Quit Tournament`, `Race Complete`, `Ship Destroyed`, `DNF`, `Lap 1` to `Lap 5`,
`Total Time`, `Gold Medal Awarded` and the rest.

| What the build does | Source |
| --- | --- |
| Draws the box (tinted panel `y` 10 to 262, rules at 10 and 240), each page's rules, headings, rows and the trophy (`gold.vex`/`silver.vex`/`bronze.vex` through the 3D pass the Pulse trophy uses) off the disc's file | read |
| Lap rows `Lap N` / lap time, `Total Time` / race time; the field's team, time (`DNF` while racing, replaced as craft finish) and fastest lap; the leg's order with the points it paid; the running totals | chosen: which value fills which cell was not read from the code |
| A Single Race: `Results`, `All Player Results`, `Proceed` (`Return to Main Menu` selected, `Race again`, `Next Race`); a Zone run opens on `Zone Results` and lists no field | order read, per-mode skips **chosen** |
| A Tournament leg with a leg to go: `Results`, `All Player Results`, `Race Standing`, `Tournament Standing`, then `Proceed` with `Next Race` (selected) and `Quit Tournament`; the last leg adds `End Tournament` before `Proceed` and offers `Return to Main Menu` | measured: the leg's tables, the standings, the autosave, then `Next Race`/`Quit Tournament` (the sentence above); `Race End Proceed` is the only screen whose redirects reach `Load Next Race`, so the menu is on `Proceed`; `Tournament Standing`'s own `Proceed Menu` (redirects to `End Tournament` and `Kill Game`) is left undriven; **chosen**: the last leg's single row |
| `Race Again` relaunches the race (`Session::race_again`); `Next Race` in a Tournament is the existing leg advance, in a Single Race the next circuit of the CIRCUIT list without the event's cell (nothing is judged or recorded); `Return to Main Menu` and `Quit Tournament` leave the finished race for `Main Menu` | chosen for the single race's `Next Race`; the rest is the redirect table |
| The outcome word (`Race Complete`, or `Ship Destroyed` when the craft has no finish) draws beside `Results`' title | chosen: no widget is authored for it |

**Not drawn**: `Race End Save` (this port has no save UI: progress persists on its own, a decision), `Enter Tag` and the tag entry (this build keeps no hi-score tag), `Race End Save
Ghost` (no ghost to save on Pure here), `Save`'s failure and ghost lines, the multiplayer
`SyncMessage`, `DebugInfo`. `Stats` and `InGame` text is the menu face scaled, as the help line is
(`LTe50325.fnt` is not loaded). A split screen or a network race several people flew keeps the
built-in table. The screens answer Cross, Start, Up, Down and the pointer (a hover selects a menu
row, a second click confirms it, a click on a page without a menu turns the page).

**Pinned by** `crates/game/tests/pure_chain_walk_ground_truth.rs` (`mod endrace`): on a real
time trial and on all four legs of Alpha's tournament flown by the autopilot, the pages are read
off the disc and filled from the race, the pages walked and the menu's rows asserted in the disc's
own words (a leg with a leg to go offers `Next Race` and `Quit Tournament`, the last leg
`Return to Main Menu`). Reverting `endrace_style` on Pure turns it red.

**Walked windowed, 2026-10-12** (Xvfb, software Vulkan, `--autopilot --autopilot-skill ace`,
mouse only, Back by the secondary button): SINGLE PLAYER, Time Trial, Venom, Alpha, Vineta K,
`Team Selection`, a flown race, the built-in results table, a click out of it, and the chain
back on `Track Selection` (the landing before 2026-12-03; it is `Main Menu` now, above). Also a Vector time trial and a Vector
single race, each through the same path. The three runs **earned no medal**, each just short
(a Venom time trial 111.43 s against the 111 s bronze limit, Vector 130.47 s and 130.75 s
against 130 s, a single race finished fourth), so each wrote an empty `[[campaign]]` row; the
medal itself is walked headless (`pure_chain_walk_ground_truth`): SINGLE PLAYER answered to
Alpha's tournament at Venom, its four legs flown by the autopilot (places 5, 2, 3, 4; 18 points,
rank 3), the **bronze recorded** in the store, and the chain read again with Beta opened and Flash's
Beta still unlisted; and the same walk to a Vineta K Venom time trial (111.78 s against the 111 s bronze
limit: judged, no medal).

### The cup on the results page

Watched on the original on 2026-12-28 (PPSSPP, software renderer, `pure-psp-eu.chd`, a Venom
single race on Vineta K, the finish forced at places 1, 2, 3 and 6 by writing the craft's
progress).

| What | Evidence | Confidence |
| --- | --- | --- |
| 1st shows the gold cup, 2nd the silver, 3rd the bronze, each inside the blue corner brackets; 6th shows neither cup nor brackets | four captures | 90 |
| The cup appears about 1.4 s after the page opens: `TrophyPanel`'s `Delay="1.4"` | frames against the authored value | 85 |
| It draws itself in a strand at a time: each of its three meshes scrolls its picture from `v` 0 to 3.0 over frames 10 to 100 of its own animation, and holds. The sampler has to clamp: with a repeating one the last frame equals the first and the logo stays half drawn | the `.vex` keys; ours with a clamped sampler matches the original's frames from empty to the whole logo | 80 |
| It turns about its vertical axis, one turn in about 2.1 s (edge on every 1.05 s) | 110 frames of the original; Pulse's trophies turn at 3.0 rad/s, 2.094 s, in code ([endrace-screens.md](../ui/endrace-screens.md)), Pure's own code unread | 80 |

### The cup's camera and size

Read off the original's own GE frames on 2026-12-28 (PPSSPP, `pure-psp-usa.chd`, the gold
cup, four moments of its turn; `scripts/psp-ge-dump.py`). The projection the cup draws under
has `cot(fov_y / 2) = 1.5697`, a vertical field of view of 65 degrees at the page's 480/272
aspect, with the widget's `nearZ`/`farZ` defaults 20 and 100; Pulse's `Team Selection` was
measured at 1.0 radian. At one radian the cup is drawn 17 % too large. With 65 degrees ours
measures the same width and height as the original at all four angles (76.5 x 60.6 units at
56 degrees of turn), and its world-space bounds match the original's vertices. Confidence 95.

| Turn, degrees | Original, units of 480x272 |
| --- | --- |
| 56.1 | 76.5 x 60.6 |
| 107.7 | 39.6 x 61.6 |
| 139.2 | 73.3 x 60.8 |
| 165.0 | 83.4 x 62.2 |

The page's `MedalBrackets` is one `<Image>` with seven colour-only child images, which go with
the cup. Which way it turns is matched by eye. Time Trial and Zone cups were not watched: they
follow the medal law above.

A RACEBOX race shows the cup too, by the same targets the events use
(`oag_tables::pure_campaign::unrecorded_cell`, `oag_raceplay::pure_pages::shown_medal`):
places 1, 2 and 3 in a Single Race or Head2Head, the circuit's own times and `ZoneMedals`
otherwise. It is for the page only: nothing is recorded, unlocked or counted toward loyalty.

The original draws each of the cup's three meshes twice. The second pass is an environment map
(`TEXMAPMODE` 2), additive, with the environment's two light axes set to the camera's X and Y,
so the cup flashes pale yellow when it faces the player and turns dark gold side on. The model
authors the extra pass (the `0x2000` batches), and the desktop draws it through the same hull
shine Team Selection uses. Compared at five angles against the original's frames, colour, flash
and size match by eye. Confidence 85.

Both console ports draw the cup too, over the same page, with a cleared depth and a clamped
sampler: the PSP parses the model off the disc image when the page first shows it, the 3DS
reads the pack the converter wrote for that medal. Both draw the second pass: the PSP through
the GE's own environment mapping, the 3DS in its vertex shader, from the normals in the
cup's `.craft` file. A 3DS folder converted before this has cups with no second pass. The
flash was seen in PPSSPP and Azahar, not on the real consoles.

## Chosen, not measured

The medal word, its inks and the context line; what the screens omit (help line, art,
map); the opening rule for Flash, Rapier and Phantom; Free Play's plain race;
counting each event's best medal once toward `MedalCount`; racing a time trial at the
mode's default laps. See
[`campaign.md`](../ghidra/functions/psp-pure-usa/campaign.md#what-is-not-determined).

## 2048 and Omega

**Not checkable, and not the same shape.** 2048 and Omega share an asset lineage with
each other, not with Pure; their campaign is a grid (2048's `mjolnir` database,
[`2048-campaign.md`](2048-campaign.md)) and their front end is HD's. Nothing here
carries over, and nothing there reads a `PI_League`.
