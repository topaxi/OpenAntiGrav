# The MODS page

MODS is this project's own screen: no original has one. It is reached from OPTIONS (the row
`oag-extras` adds) on every title. The decision is
[ADR-0098](../architecture/adr/0098-the-mods-page-is-a-list-of-mods-and-a-detail-page.md), the order of its rows [ADR-0134](../architecture/adr/0134-the-mods-list-is-in-load-order.md); what a
switch does to the game is [mods](../tools/mods.md#the-mods-page).

## The list

One row per mod the run has: its name on the left, `ON` or `OFF` on the right. The built-in
`oag-extras` reads `ALWAYS ON`. A candidate that did not load reads `OFF`, and a mod whose rows
did not fit keeps its switch; both are marked with their error in the note line. Names over 24
characters are cut with `...`.

| Input | On a mod's row |
| --- | --- |
| Accept (cross, or Start; Enter or `X` on a keyboard) | opens the mod's detail page |
| Square (`C` on a keyboard) | toggles the mod where it stands |
| Left, right | step the switch, as on any value row |
| Back | leaves the list |
| Click or tap on the name | opens the detail page |
| Click or tap on the `ON`/`OFF` column | toggles |
| Hover | selects, and never scrolls the list |

The footer's Square prompt reads `TURN ON/OFF` (`OAG_MODS_TOGGLE`) while the selected row can be
toggled, and is a click target like every footer hint. The built-in and a mod that never loaded
show no prompt, have no toggle column and only open. **2048 shows no prompt**: its menus draw no
footer legend ([back-and-help.md](back-and-help.md), "Footer hints are clicks").

On a text-row title (Pulse, Pure, 2048) the toggle column is the right-hand 22 % of the row. On
Wipeout HD and Omega it is the value block and the label block's two step arrows.

Accept opens rather than the circle, because the circle is Back on every title and pressing but
Pulse's PS2 and Pure's PSP ([back-and-help.md](back-and-help.md), "The resolver").

## The order

The built-in first, then the mods in [load order](../tools/mods.md#mod-order), the winning one on
top, then the candidates that did not open. A toggle moves no row. BACK from a detail page returns
to the same row of the same list.

A mod that is off fades its whole row, name and value, at once when it is switched
(`Menu::is_off`, `Skin::faded`): the row's own ink at `MenuSkin::off_row_percent` of its alpha, 50 and
75 (selected) on every title but Pure, whose bare light text on white takes 68 and 85. No front end authors an ink for a row that is off and
can still be stepped (HD and Omega author `arrow_inert` for a disabled row's arrows only), so the
fractions are chosen. A mod that did not load is not drawn this way: it keeps its `!` and its
dimmed value.

A switch or a move rebuilds the menus (see [mods](../tools/mods.md#the-mods-page)). The rebuild
carries over the cursor's mod, the scroll window and whether a pointer put the cursor there; the
MOD row is set before the trail is restored, so the rows it offers (SETTINGS, ORDER) keep the
cursor (`oag_game::mods::restore`).

## The detail page

The page ADR-0078 gave every mod: a MOD row that steps through the mods, ENABLED, ORDER (its place in the load order;
a step moves the mod, wrapping at either end), SETTINGS
(only while the mod is on and its `menu.toml` names a settings page) and the detail lines (id,
version, authors, licence, what it adds, channels and problems). Stepping the MOD row moves the
list's cursor with it, so BACK lands on the mod the page showed.

## Headless

`--menu-page mods` draws the list as it is entered, `--menu-page mods:<mod id>` with the cursor on
that mod, and `--menu-page mod_detail:<mod id>` that mod's detail page. In a `--drive` script
the list's rows are selected by mod id (`select oag.hillside; press square`), and the detail
page's switch by `set mods.enabled=off`.

## How it is built

- `assets/ui/menu.toml`'s `mods` page has `item_page = "mod_detail"` and one template row,
  `values_from = "mod_list"`; `oag_game::mods::expand` makes one row per mod
  (`Definition::expand_rows`, as the MUSIC page does).
- `oag_ui::menu` (`menu/items.rs`) gives a page with `item_page` its behaviour: accept reports
  `MenuEvent::OpenItem`, Square steps, entry sorts. A mod's own page cannot be one.
- The session opens the detail page (`session::mods_page`, `open_mod_item`) and applies a row's
  switch through the same `switch_mod` the detail page's ENABLED uses.

## Tests

- `oag_ui::menu::tests::items`: the order on entry and re-entry, accept, Square, the footer
  words, the click targets on a text-row and a HD skin, and what a rebuild keeps.
- `crates/game/tests/mods_list.rs`: the rows built from a mod listing, which mod Square names,
  open and back.
- `drive_ground_truth::the_mods_page_turns_a_mod_off_and_on_and_what_it_adds_goes_and_comes_back_live`
  (disc-backed): Square on the list, the order, the cursor through the detail page and the saved
  `[mods] disabled`.

The ORDER row's hint (`OAG_MODS_ORDER_HINT`) is its row subtitle. A page with detail lines under
its rows draws the subtitle under the last of them (`Menu::set_lines_below`): one line, shrunk to
fit the lines' columns. Pulse draws it while ORDER is selected, in its measured help line's size and
colour; the other titles, which author no help line, draw it at all times; the others three quarters of a row's, and HD and Omega put it in a box of
their row art. The placement under the lines is chosen, not measured. Omega's row text
is white for its black bars and its backdrop is light too, so the plain lines there take the page
title's ink (`MenuSkin::detail_in_title_ink`); the lines of RECORDS and REPLAYS keep the row
text's on their dark backing. The amber notes (AI PILOTS' axis line, a row's `!` note) are weak on
that backdrop and are unchanged. 2048's front end reaches the MODS page
from a MODS tile after the disc's own on its EXTRAS screen, and BACK returns there.
