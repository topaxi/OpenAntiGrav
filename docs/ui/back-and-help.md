# Back and Help on every front-end screen

Which pad button leaves a front-end screen and which opens its Help is **one decision per title,
pressing and player's choice**, taken in one place and handed to every screen model that asks.
No screen names the circle or the triangle as its Back.

## What the original does

The disc's front-end XML never says "circle" for Back. It says `backward` and `cancel`, and each
executable binds those abstract controls to a pad bit:

- the PSP's `Input_ParseButtonName` binds both to the **circle** on Pulse (and to the **triangle** on
  Pure, below);
- the PS2's binds both to the **triangle** (`docs/ghidra/functions/ps2-pulse-eu/input.md`, "The
  divergence", confidence 90). Pulse on the PS2 then authors Help on the circle where the PSP
  authors it on the triangle, and the footers draw the pair that way round;
- **Pure's PSP executable binds both to the triangle** (`FUN_08898af8`, `Input_ParseButtonName`,
  returns index `6` for `backward` and `cancel`, the index its own `triangle` returns;
  `docs/ghidra/functions/psp-pure-usa/input.md`, confidence 90), and its footers draw the triangle
  beside `BACK`. The Pure EU disc's footers agree; its executable is not in Ghidra.

A screen that wants a different button for something names it in its own `Redirect`
(`forward="circle"`), and that wins over any rule. Our parser reads the abstract names as the PSP's
(`oag_core::buttons::button_from_name`: `backward`, `cancel` are the circle), which is harmless today: the only
consumer of a parsed `Redirect` button (`Screen::redirect_for`) is 2048's boot chain
(`oag_ui::frontend::wipeout2048`), and no Pulse screen's Back goes through an XML redirect.

## Census of the authored redirects

Method: every front-end XML of the disc, expanded where shortened (`oag-wad extract <image>:<wad>
-o DIR --expand`; the HD, Omega and 2048 `.xml` entries read by path out of their PSARCs), then
`scripts/fe-redirect-census.py DIR --buttons`, which prints each `Redirect`'s screen, `forward`,
`backward` and target. Pulse's PS2 `WADS2.WAD` (210 XML entries) and PSP `Data.wad` and
`FEData.wad` (215 and 64), Pure's three WADs, HD's `DATA00`-`DATA06`, Omega's merged `data00`-`data09`
and 2048's `data.psarc` were read. The values are the disc's own data (confidence 95); the readings
below leave out the directions, `start`, `none` and the movie-skip screens.

**Where the pressings differ** (every other authored redirect is the same on both):

| Screen | Pulse PSP | Pulse PS2 | Meaning |
| --- | --- | --- | --- |
| `Cell Selection` | `forward="triangle"` to `Cell Help` | `forward="circle"` | Help |
| `Team Selection` | `triangle` to `Team Help`; `square` to `Pre Race Music Select` | `circle` to `Team HelpSingle`; `square` to the music select | Help, Music |
| `Tournament C` | `triangle` to `Tournament Help` | `circle` | Help |
| `Track Creation` | `triangle` to `Track Help` | `circle` to `Track HelpSingle` | Help |
| `Single Player`, `Split ScreenH`, `Split ScreenV`, `Cell Creation`, `Tournament CSplitH`/`V`, `Track CreationSplit` | no such screen in the PSP's XML | `circle` to each screen's own Help; `Cell Creation`'s `square` opens `Create Menu` | Help |
| `Team SelectionSplit` | no such screen in the PSP's XML | **no face-button `Redirect`**: `Team HelpSplit` is named only by a `Watch` on the directions (which freezes the page while it is up); what presents it is not in the XML | none authored |
| `Stats - 1` to `Stats - 12` | `forward="circle"` to `Profile` | `forward="triangle"` to `Profile` | Back |
| `DisplayProfileLoadList` and the other seven memory-card lists | none | `forward="triangle"` to `Manage Profile` | Back |

**The same on both**: `Cell Help` and the other Help overlays close on `cross`, `triangle` or
`circle` (three `Redirect`s with `backward=`); `forward="backward"` (the abstract Back control) on
`Cell Selection`, `Cell Setup`, `Cell Creation`, `Records`, `Profile Details` and the PSP's `Manual
Top Level`; `forward="start"` on the pause screens; any of the five face buttons on the movie-skip
screens (`LogoFMV`, `Play Intro`).

**Pure, HD, Omega and 2048** author no Help redirect on the circle or the triangle. Pure has only
`backward` tokens and the demo's `any`. HD: `Stats - n` leaves on `circle`, the studio logo and
the movie screens skip on any face button, the in-game and photo screens on `square`/`start`. Omega
re-ships HD's and 2048's files (`forward="backward"` on `Records` and `Cell Selection`, `forward="cancel"` on
`WOW Download`). 2048 adds `circle` on `Demo Build Vita Lobby` and `Demo_Definition`'s
`dlcTestScreen`, and `start` on its tutorial movies. Where the XML names no button the executable decides: the titles whose `backward` is not the
circle are Pulse on the PS2 and **Pure on the PSP** (read in its executable, not inherited). For Omega and 2048 the resolver is **ported** (the same table, tested for
both: `the_roles_a_screen_is_handed_on_every_title_pressing_and_choice`); that their `backward` is the circle is
**inherited from HD by lineage and open**: HD's `Stats` pages author it, and the static read of the button-name
parser in Omega's `eboot.bin` and 2048's executable was not done.

## The resolver

`oag_title::Title::menu_buttons(platform, choice, authored_help)` returns
`oag_title::prompts::MenuButtons { back, help, glyph_swap }`. `FrontEnd::back_button(platform)` is the
title's and pressing's own Back (Pulse's PS2 and Pure's PSP: the triangle, everyone else: the circle;
`back_button_ps2`, `back_button_psp`);
`choice` is CONTROLS > BUTTONS > MENU BACK (`original`, `circle`, `triangle`); `authored_help` is the
screen's own Help redirect (the triangle where it authors none). Back is the choice, or the
original's under `original`. Help is the screen's authored button unless Back takes it, and then
it is the button Back displaced.

| Title and pressing | Help authored on | choice | back | help |
| --- | --- | --- | --- | --- |
| Pulse PS2 | circle | original | triangle | circle |
| Pulse PS2 | circle | circle | circle | triangle |
| Pulse PS2 | circle | triangle | triangle | circle |
| Pure PSP | triangle (none authored) | original | triangle | circle |
| Pure PSP | triangle (none authored) | circle | circle | triangle |
| Pure PSP | triangle (none authored) | triangle | triangle | circle |
| every other title and pressing | triangle | original | circle | triangle |
| every other title and pressing | triangle | circle | circle | triangle |
| every other title and pressing | triangle | triangle | triangle | circle |

`oag_game::prompts::roles` turns it into `oag_ui::roles::Roles { back, help }` (buttons, not prompt
codes), `Session::roles()` and `Session::roles_with_help(authored)` read it from the live settings,
and the session hands the result to the screen model that is up, every tick, before it reads the
pad. A choice therefore applies the moment the CONTROLS row changes. The tables are
`oag_game::prompts::tests::the_roles_a_screen_is_handed_on_every_title_pressing_and_choice` (every
title, pressing and choice) and `oag_title::prompts::tests`.

## What each screen asks

| Screen | Model | Back is |
| --- | --- | --- |
| Menu pages, the pause menu's sub-pages, REPLAYS and every settings page | `oag_ui::menu::Menu` | `Roles::back` (`Menu::set_roles`); at the pause root Back is silent, as `backward="none"` authors |
| Track Select, Ship Select, Team Selection, the split seats' pickers | `oag_ui_screens::picker::Picker` | `Roles::back`; Help `Roles::help`, seeded from the screen's own `Redirect` to its Help (`picker::help::Help::button`) |
| Campaign Selection, Grid Selection | `CampaignSelection`, `GridSelection` | `Roles::back` |
| Cell Selection | `CellSelection` | `Roles::back`; Help `Roles::help`, seeded from the screen's own `Redirect` to `Cell Help` (`authored_cell_help`) |
| End of race: `EndRace Menu` | `EndRaceMenu` | `Roles::back`; the original authors no Back here (the results pages and the menu answer a confirm), so it is the Back cue only |
| The on-screen keyboard, the tag entry, yes/no dialogs | `Keyboard`, `TagEntry`, `Confirm` | `Roles::back` cancels; their hint lines name it (`OAG_KEYBOARD_HINT`, `OAG_TAG_ENTRY_HINT`, below) |
| Photo mode | `Session::tick_photo` | `Roles::back` leaves; the camera reset is `Roles::help`, the face button Back displaced; the legend names both |
| The replay viewer | `Session::tick_viewer` | `Roles::back` leaves (inside a title; the viewer has no Help) |
| The disc chooser | `Launcher::update` | `oag_game::prompts::chooser_back`: no title is known, so MENU BACK `circle` or `triangle` as chosen, else the platform-neutral circle |
| Pure's chain, the window layout and seat assignment screens, the LAN and online lobbies and the local join screen | `pure_chain::Choice`, `window_layout::Picker`, `SeatAssign`, `Lobby::set_back` | `Roles::back` |
| The campaign editor | `Session::tick_campaign_editor` | `Roles::back`; the editor's second face action is `Roles::help` |
| 2048's touch front end | `oag_ui::frontend::Frontend` | `Roles::back` (`Frontend::set_roles`); `Roles::help` is its Home key |
| The paused race | `Session::tick` | `Roles::back` leaves the race; the secondary mouse button taps it |
| The ffmpeg download | `Session::sync_ffmpeg` | `Roles::back` cancels |

**What stays on the physical button**, and why:

- **A race that runs.** The circle is the absorb (`oag_raceplay::weapons`) and the triangle is not
  Back there; nothing reads `Roles`.
- **The screenshot notice.** It dismisses on the notice's own spent-buttons list, apart from the
  front end's frame.
- **Photo mode and the replay viewer inside a race** read the device through `Controls::view_take`,
  apart from the front end's frame, but take the buttons from `Roles` all the same: they are ours and
  have no original Back, so they follow the pressing's (Pulse PS2: the triangle) and the player's
  choice like every screen. The running race itself reads no roles.
- **The disc chooser** (`oag-game --launcher`), before any title is known, has no pressing's own
  Back to follow: it takes MENU BACK `circle` or `triangle` when the player chose one, and the
  platform-neutral circle for `original`.
- **Escape and the secondary mouse button** emit Back directly on every screen, on every title,
  photo mode and the viewer included.
- **The keyboard's keys** stay bound to the buttons they always were (Backspace, `Z` and `Y` are the
  circle, `V` the triangle), so on the PS2 under `original` `V` leaves.

## The consoles

The PSP and 3DS menus read `[controls] menu_back` through the same
`oag_raceplay::front::options::Options::menu_buttons`, and the pad is read with the two buttons
exchanged (`n3ds_drive::replay::Pad::for_menu`), so every page keeps leaving on its own Back. The
3DS names B for circle and X for triangle in the row, the footers and the name prompt
(`n3ds_drive::buttons`, the one table of names and glyphs). Its disc chooser takes the chosen
button physically, as `oag-game --launcher`'s does.

## Footers

A footer's glyph is a stand-in codepoint inside the disc's own prompt string (`oag_title::Prompts`),
not a widget a screen could ask a button of, so it stays a substitution: when `Back` is not the
button the disc authored its footers for (`MenuButtons::glyph_swap`), `oag_game::prompts::substitution`
draws the circle's and the triangle's stand-ins the other way round, and `Help` follows because
it is the displaced button. The same resolver decides both halves, so a footer and the screen
cannot disagree. Stills (Pulse PS2 EU): `original` draws the triangle beside `Back` and the circle
beside `Help` on Track Select; `circle` draws them exchanged.

## Key hints

The line printed when the menus open (`OAG_HINTS_SHELL_KEYS`, `crates/game/src/app/hints.rs`) names
the keys bound to the resolved Back (`Controls::bound_keys`, the live table, so a rebind shows) and
the pad button's word (`OAG_HINTS_BUTTON_CIRCLE`/`_TRIANGLE`) through its `%s`: `backspace, z, y,
circle or escape goes back` on every title and pressing but Pulse's PS2 and Pure's PSP under `original` or
`triangle`, where it reads `v, triangle or escape goes back`. The on-screen keyboard's and the tag
entry's hint lines (`OAG_KEYBOARD_HINT`, `OAG_TAG_ENTRY_HINT`) take the button's word the same way,
and the campaign editor's fill key names the face button Back displaced. English, German and
Brazilian Portuguese carry the placeholder (machine translations, `human = false`); French names the
two button words in its `[untranslated]` table and falls back to English with the rest of its hints.
German's old sentence named the key `Rücktaste`; the key names now come from the binding table and
are not translated.

## Footer hints are clicks

Every key or button hint on screen is a click and touch target: a glyph and its label (`(O) Help`,
`(X) Confirm`, `(△) Back`, `(□) AI difficulty`, `Music playlist`) press what the button does, and a
hint whose button does nothing on that screen does nothing. A click is `Controls::tap(button)`, the
keyboard latch that feeds the same `buttons` the pad does, so it goes through `Roles`, the picker's own
Back and Help and the MENU BACK choice with no second path; it is consumed ahead of the stage's own
pointer handling and the stage never sees it as a click on a row. No hint adds an action, and none
gets a pressed or hover look the screen does not already have.

How the hints are found (`oag_ui::hints`):

- **The disc's own footers** are read off the draw list. `Renderer::collect_hints` scans the
  `Vec<Draw>` of a frame: a prompt stand-in glyph (`oag_title::Prompts`, per title) that opens a
  string and the word after it, or a glyph-only string and the nearest word to its right on the same
  row. A glyph in the middle of a sentence, a d-pad glyph (four controls), wrapped text and the
  clipped ticker are not hints; `Scope::ButtonsFace` needs the glyph in the Buttons face. The control a
  hint presses is the glyph **as drawn** (`Substitution::button_drawn`): under MENU BACK `circle` on
  Pulse's PS2 the footer draws the circle where the disc authored the triangle, and the hint taps the
  circle. This covers the menu pages, the pickers, the campaign screens, the pause menu and the end
  of race screens on Pulse, Pure, HD and Omega, one mechanism. HD's and Omega's
  `NavigationController` start the word inside the glyph's cell, so a word that begins past the glyph's
  middle still belongs to it.
- **Our own legends** are laid out with `oag_ui::hints::Entry`/`Line`/`legend` beside the text they
  draw: photo mode (`CROSS Take`, `SELECT Camera`, `SQUARE HUD`...), the replay viewer's key row, the disc chooser
  (`ESC QUIT` is `Session::escape`, not a button). The on-screen keyboard's
  and the tag entry's hint lines are wrapped text, so `legend_wrapped` places each entry's rectangle
  on the line the renderer breaks it to; the cell and glyph entries of the tag row name no one
  control and are not targets. While a prompt is up the page's footer under its scrim is not a target.
- **2048** draws no key hints (a touch front end), so there is nothing to wire; its in-race pause is
  the touch icons. **Omega** is HD's front end and goes through the first path unchanged.

Two lines of ours that leave a network race are targets too, across the screen's width: the wait's
leave line under a loading screen (`session/hints.rs`, `leave_line`) and the last line of
RECONNECTING.

While a finger is what spoke last (`Skin::touch_rows`), the on-screen keyboard's keys grow into the
room above the hint line, up to a tenth of the screen's height (HD's were about 2.4 mm on a 6.2 inch
phone), and a question's two answers are targets that tall on their own line. **Chosen, not
measured.** Omega draws HD's front end, so the HD changes reach it through that code (not walked
on Omega). 2048's placeholder menu is our own screen and Omega does not use it.

A touch build (2026-12-24) has two more ways out, since iOS has no Back:

- A name keyboard and the tag entry draw a BACK box at the top right (`touch_back.rs`), above
  where the phone's own keyboard rises.
- A race of this machine's own shows the wait's leave line across the top of its loading screen
  (`session/waiting.rs`). Leaving goes back where the race came from. An attract demo's load, a
  benchmark's and a load pushed over menus have no such line.

While a finger is what spoke last, the join, list and room screens draw rows 0.12 of the picture's
height (`join/touch.rs`), about 8 mm on a 6.2 inch phone in landscape. A list too long for them
scrolls under a drag and keeps START and BACK on the last line. **Chosen, not measured.**

The join and room screens keep between the title's own rules (`Skin::set_chrome`): a status line
over the rows starts under the header rule and crowded rows end above the footer. Measured on
the PSP Pulse, HD, 2048 and Pure discs (not Pulse PS2 or Omega), only Pure's rows move: its rule
runs close under the title and its footer starts higher than the screen's usual row limit.

Drive: `draw` forces a drawn frame (hints are collected from drawn frames only), `click hint
<button|escape>` clicks the hint that presses it, and `expect hints=<button>` reads the list in the
state line (`docs/tools/oag-game.md`).

## The pickers' Help overlays

`Track Creation` and `Team Selection` each author a `Redirect` whose `forward` is a face button and
whose `goto` is the screen's Help: `Track Help`, `Team Help` (`triangle`) on the PSP, `Track
HelpSingle`, `Team HelpSingle` (`circle`) on the PS2. `oag_ui_screens::picker::help::Help` reads that
screen off the same XML (`Layout::help`), the picker opens it on `Roles::help` and closes it on
cross, triangle or circle (the three `Redirect`s the overlay authors: Back closes it and does not
leave), or on a click or the secondary button, and `oag_game` draws it with
`campaign::cell_help_draw` in a pass after the page, its footer and the 3D preview, so the overlay's
dimming covers the craft too (`Renderer::renew_quad_buffer` gives that second pass its own buffer). `--drive` reports it as `screen.help`
(`open` or `closed`, only on a screen that has one) and `screen.help_text` (the selected team's own
paragraph).

- **Team Help's second paragraph is the selected team's own description.** `TeamSelection_Update`
  writes the `Team Ship Help` widget from the team's `HelpText` each time the selection changes
  (read on the PSP, `docs/ghidra/functions/psp-pulse-usa/race-box-screens.md`, confidence 90):
  the PSP's team definition authors `helpText="MSC_TEAMDES_<team>"` per team and ours shows it
  (`Picker::with_help_texts`, `Help::draw`); the PS2's authors none, and its executable writes the
  empty field all the same, so the PS2's paragraph is blank.
- **Not drawn, and why.** `Tournament C` has no screen model in this build (so `Tournament Help` has
  nothing to open from) and `Pre Race Music Select` is a `MusicList` widget, not a Help overlay:
  both are new screens (thread `ps2-picker-help-screens`). Their footers are unchanged.
- **Pulse's split screens.** `Track CreationSplit`'s `Track HelpSpilt` is `Track HelpSingle` with a
  488-high dim (a diff of the two screens), and a split race's Track Select is read from `Track
  Creation`, so its Help is the one above (a split-race drive is not possible: `--drive` has no step
  that seats a second pad). `Team SelectionSplit` authors no face-button `Redirect` to `Team HelpSplit`
  (census table), and the PS2 executable's `TeamSelection_Update` only checks whether that screen is
  present and names its Help state by the split flag, nothing opens it (`race-box-screens.md`, "What
  presents `Team HelpSplit`", 85): the shared Ship Select has no Help on the disc, so its halves open
  none.

## Tests

- `oag_ui::roles::tests` and a `..._on_the_button_it_is_handed` test on every model above;
- `oag_game::prompts::tests::the_roles_a_screen_is_handed_on_every_title_pressing_and_choice`, and
  `oag_title::prompts::tests::back_and_help_never_share_a_button` (Pulse's PS2 under `original`
  with a screen that authors no Help once handed Back and Help the triangle);
- `oag_game::app::hints::tests` (the hint sentence on every title, pressing and choice, and that
  every language words the Back button through `%s`);
- `oag_ui_screens::picker::tests` (`help_opens_on_the_roles_help_...`, `on_the_ps2_the_circle_helps...`);
- `campaign_cursor_ground_truth` (disc-backed, `#[ignore]`d): on Pulse PS2 EU's race page, track picker,
  ship picker, keyboard prompt and pause GAME OPTIONS page, for each choice of MENU BACK one launch presses
  the button that is not Back (`expect` the screen still up), then Back (`expect` it left): `pulse_ps2_*`.
  The PSP's race page, track picker, prompt and pause page, and HD's race page, still leave on the circle
  (`pulse_psp_*`, `hd_race_page_still_leaves_on_the_circle`). The campaign screens are the tests of the same
  file above them. Photo mode and the replay viewer leave on the triangle under `original` and on the circle
  under `circle` on Pulse PS2 EU, on the circle on the PSP (`..._photo_mode_and_viewer_...`; Escape leaves photo mode
  on every choice, and the camera reset sits on the other face button); Track Select and Ship Select open
  Track Help and Team Help on `Roles::help`, Back closes the overlay and then leaves, for each choice on both
  pressings (`..._opens_..._help_on_the_...`).
- `footer_hint_ground_truth` (disc-backed, `#[ignore]`d, `crates/game/tests/`): on Pulse PS2 EU and PSP EU
  the race page, Track Select, Ship Select, Cell Selection (Help opens on its hint, Back leaves), the
  pause menu, end of race, photo mode and the replay viewer, for each choice of MENU BACK: the hint for
  the resolved Back leaves and the other face button's hint is absent, so a swap puts the click where the
  press is; HD's Track Select leaves on the circle and the d-pad glyph is not a hint; Pure's race page
  leaves on the triangle (`pure_back_is_the_triangle_...`) and the name prompt's hint line cancels. With
  the pointer routing dropped every one of them fails. Model tests beside the legends:
  `oag_ui::hints::tests`, `oag_game::photo::tests`, `replay_view::tests`, `launcher::tests`,
  `app::overlay::tests`.
- All 33 menu comparison pairs (2048, HD, Omega, Pulse PSP, Pulse PS2, Pure) re-rendered with the build
  before this change and after it are byte-identical: no pair moved.
