# A screen on a window taller than its grid

Every front-end screen is laid out in its title's own grid (480x272 on the PSP, 640x448 shown as
16:9 on the PS2, 1920x1080 on HD and Omega, 960x544 on 2048), and the renderer fits that grid into
the window without distortion. On a window taller than the grid the picture used to be centred
with an empty band above and below it. Now the chrome reaches the window's edges.

**Chosen, not measured** (the originals ran at one shape, so there is no confidence score). The
request of 2026-11-28 was that the top and bottom should be properly aligned with the top and
bottom of the actual viewport; the rule below is how that was done. Code: `oag_ui::bands`.

## The rule

`extra_rows` is the number of grid rows the window shows above the grid, and again below it. A
window within 1 % of the grid's display shape counts as that shape: the `psp` aspect is
30:17, which is 0.7 % taller than the 16:9 grids, and those must not move.

| Part of the screen | On a taller window |
| --- | --- |
| A picture or fill covering the whole grid (backdrop, dim, background movie) | grows over the window: a flat fill stretches, a picture scales uniformly about the middle and its sides are cropped |
| The frame's marks, a screen's title, the footer legend, ticker and prompts | move to the top or bottom edge by where they sit |
| The footer prompts an XML screen draws among its own widgets (end-race, campaign, pickers) | move down (`Layers::footer_in_body`) |
| Content: lists, tables, panels, craft previews, headlines | stay where the grid put them |
| Pulse's race load, the tip's picture with its words | keeps its shape and hangs from the top, its edges carried on ([below](#pulses-tip-card); [loading-screen.md](../ghidra/functions/psp-pulse-usa/loading-screen.md)) |
| A loading screen drawn from a layout file (HD, Omega, 2048, a mod track's) | the elements the file marks `edge = "top"` or `"bottom"` move to that edge ([screen-layout.md](../formats/screen-layout.md)) |

The chrome lines come from the frame itself: the bottom of the marks hung on the grid's top edge,
and the top of those in its lower half (`Frame::content_bottom`, 236 of 272 on Pulse). A screen
drawn without a frame uses the outer 12 % of the grid. The title, the footer and the marks keep
their own margin to the edge they move to, so the screen at 4:3 has the same top and bottom
spacing as at 480:272. The spare rows end up between the content and the chrome.

Chrome starting up to 1 % of the grid's height above the footer line counts as footer: Pulse's
tip ticker starts at 235 of 272, one unit above the bar it scrolls on. Content gets no such
slack, because the eighth row of a full Eliminator table starts on the same line.

**Content stays put on purpose.** A results table with eight rows reaches into the footer's rows
(its last rule sits at 252 of 272); moving by position would tear a row off its table, so only
what a screen names as chrome moves. The shift is made on the draw list in grid units, so what
reads positions off the drawn list (the footer's click rects) follows it, and rows and pickers that
hit-test against their own model do not move.

The shift is applied by `Layers::flatten`/`zoomed` once `Skin::set_reach` has said what the window
is: `MenuStage::render`, the end-race runtime, the loading screen, the disc chooser and the
headless `--menu-page` captures set it (the loading screen through `Screen::draw_list_in`). The race load's [fly-by panel](../gameplay/race-intro.md)
uses the same `extra_rows` with its own split into two bars, and the loading wave is drawn in a
viewport of the screen's shape flush with the bottom (`bottom_viewport`).

## A wider window

The PSP's grid is 480:272, 0.7 % narrower than 16:9, so a 1920x1080 window shows 7 pixels beside
it on each side, and 2560x1080 shows 327. With `aspect = "free"` a finished race is drawn there,
undimmed, next to its results. `extra_columns` is the number of grid columns the window shows left
of the grid, and again right of it. It has no tolerance, unlike `extra_rows`.

| Part of the screen | On a wider window |
| --- | --- |
| A picture or fill covering the whole grid | grows over the window; a picture scales uniformly about the middle and its top and bottom are cropped |
| A strip running from the grid's left edge to its right one (a table's rules, row fills and header) | is drawn out to the window's sides |
| Everything else: marks, titles, lists, footer | stays where the grid put it |

2048's campaign map is a canvas, not a grid of widgets: its lattice, hatched and dotted cells,
cards, wave and tiles are drawn out to the window's edges on a wider or a taller window
(`Frontend::set_window`), and its chrome stays on the grid. Checked 2026-12-23 by driving the
native and HD maps at 1720x720, 2560x720 and 1024x768; at 1280x720 the picture is as before.

Checked 2026-12-17 with `--menu-page` on Pulse PSP (EU), `endrace-results`, `endrace-rewards`,
`endrace-menu` and `main`: both sides filled at 1920x1080 and 2560x1080, and no pixel moved at
1440x816 and 960x720. At 21:9 the soft glow of the results' total row still ends at the grid.

## Which settings show a band at all

Measured 2026-11-29 with `--menu-page endrace-results --size 960x720` on Pulse PSP (EU):

| `[display] aspect` | Before | Now |
| --- | --- | --- |
| `free` (the default) | 88 rows of black above and below | none |
| `ps2` (4:3) | 88 | none |
| a taller `w:h`, e.g. `4:5` | 197 | none |
| `psp` | 88 | 88 |
| `wide` (16:9) | 90 | 90 |

Under `psp` and `wide` the whole picture is boxed by the player's own choice of shape
(`oag_display::display::viewport`), which no screen can undo.

## Census (2026-11-29)

Each page at 960x720 (4:3) and 1152x720 (16:10) with `aspect = "free"`, read by eye; the two
shapes gave the same answer per row. "Fills": nothing but background reaches the edges and the
chrome is on them. "Boxed": a band the screen does not draw in.

| Screens | Before | Now |
| --- | --- | --- |
| Pulse PSP and PS2: menus, pickers, campaign, end-race (Results of every mode, split, Rewards, Menu), pause, loading | boxed | fills |
| Pure: menus, pickers, loading | boxed | fills |
| HD: menus, pickers, campaign | backdrop fills, widgets boxed | chrome on the safe-area edges (the black above the Fury cloud is its art: `--fury-tint 0` leaves a plain black window) |
| Omega: menus, pickers, campaign | backdrop fills, widgets boxed | fills |
| 2048: this build's menu pages (black) | boxed (invisible) | title on the top edge |
| Loading screens: Pulse, Pure | boxed | background fills; the Pulse wave on the bottom edge |
| Loading screens: HD, Omega, 2048 (laid out from a file) | boxed (HD's black ground hides it, its chrome centred) | background fills; the title and rule on the top edge, the lower rule and wait lines (2048: the meter) on the bottom |
| Disc chooser | boxed | fills |
| Pause screens of HD, Omega and Pure | centred panel over a full-window dim | unchanged, nothing at the edges to move |
| HD end-race, 2048 end-race touch pages | centred card | unchanged |
| End of a race on Pure and Omega (this build's results board) | centred panel over a full-window race | unchanged |
| 2048's disc front end (`TitleScreen`, `GameModeChoice`) | boxed | **still boxed** |
| Pulse boot screens and Language Selection | black on black | unchanged |
| Boot intro movies | letterboxed video | unchanged: filling would crop the picture |

Two things the census found that this change did not cause: Pure's Team and Track Selection lists
run past their footer, and a Pulse split rewards panel clips a five-digit loyalty total on the right.

## Verification

- `oag-game taller_window_ground_truth` (disc-backed): the Pulse results' top bar and footer at
  4:3 sit where they sit at 480:272, and the live main menu and results over a finished race reach
  the edges.
- `taller_window_ground_truth`: HD's two loading rules sit as far from the edges at 4:3 as at
  16:9. `oag-hud loading_layout::tests` pins which elements each shipped file marks.
- The HD, Omega and 2048 loading screens (and 2048's event-card load) are identical to the build
  before the change at 960x540 and 960x544.
- `oag-ui bands::tests`: no 16:9 or 30:17 grid moves in either shape's default viewport.
- Pixel diff against the build before the change, same fresh profile for both: 59 of 59 census
  pages identical at 960x544, and 32 of 32 HD, Omega and PS2 pages identical at 960x540.
- 2048 and Omega: both go through `oag_ui::bands`; nothing here is a per-title law.

## Pulse's tip card

The words sit on marks in the picture, so the card keeps its shape and carries its own edges
(`crates/ui-screens/src/loading/tip_card/edges.rs`):

- **Wider:** the picture's right column is stretched to the window's side (the ground and the
  band behind the help line), and its left column fades to black. Both are taken two texels in.
- **Taller:** the card hangs from the window's top, so the LOADING tab stays on the edge, and its
  bottom row turns into the ground over 40 of the picture's 256 rows, blurring as it goes. The
  ground is each column's median over every tip's bottom row, which a ship reaching the foot of
  a few pictures does not move. The wave is flush with the window's bottom, as above.
- **Not tried:** centring the card and moving the tab alone to the top. The tab is part of each
  picture, with artwork behind it on Quake, Airbrakes, Online and Ship Skin, so moving it means
  repainting what is under it. A square window keeps about 40 % of plain ground under the card.
- Where artwork reaches the picture's left side (Quake, Airbrakes, Online, Ship Skin), a wider
  window shows it fading to black over a short span.

Any width beside the grid is carried, with no tolerance: the PSP's grid is narrower than 16:9 by
7 pixels at 1920x1080. A window of the grid's own shape draws the card as it is; at 16:9 the PSP
card differs from that by at most 2 of 255 levels, away from its two edges. Checked 2026-12-25 on every tip of the
PSP (USA) and PS2 (EU) discs at 4:3 and 21:9.

