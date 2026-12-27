---
status: measure
titles: [pure, 2048]
updated: 2026-12-27
summary: "Live pass over Pure's selection screens under the ink-centred band; 2048's PS TV pointer behaviour unread"
---

# Pointer input: what the mouse and the touchscreen still cannot do

Every screen the front end draws answers a mouse and a finger since
2026-09-14, and each title draws its own cursor - the whole design is on
[menus.md](../../docs/architecture/menus.md) under "A mouse and a finger",
and `assets/cursors/README.md` lists the five SVGs. Verified live on X11
with `xdotool` against Pulse (PSP EU: PRESS START by click, hover-select,
click into OPTIONS, right-click back, QUIT), HD/Fury (strip hover, tab
click, a list row's step arrows both ways, right-click back, QUIT) and
Pure (its own cursor draws over the white language picker; hovering a row
selected the row *below* until `oag_ui::pointer::RowInk` centred the band
on the face's capitals - see menus.md's "A row of plain text gets its band
from the face's ink" - after which the maintainer reported the picker
"feels good now"; the same fix reaches Pure's selection screens through
`menu::Skin::set_row_ink`, unverified live). **The Race Campaign's `Grid
Selection`/`Cell Selection` joined this set the same day**, in the
`campaign-pointer` lane, after this file's own opening line was already
written ahead of them - see `oag_ui_screens::campaign::pointer` and
`docs/ui/campaign-screens.md`.

## Open

- **Camera gestures live elsewhere now.** Photo mode and the replay viewer read
  `oag_input::gesture::Gestures` (two fingers, pinch, twist, double tap); `Pointer`
  still follows one finger. The phone pass for them is
  `touch-photo-and-replay-need-a-phone-pass.md`.

- **Footer hint clicks are drawn-list based, so a hint the draw list does not
  carry is not a target.** Every glyph-and-word footer and our own legends
  are (`docs/ui/back-and-help.md`, "Footer hints are clicks"). Open: Pure's
  square disc (`ά`, `Stats` face) is mapped off the shape of its cell and no
  footer draws it (75), so a Pure footer that does would be the first live
  check; the tag entry's `CROSS/START ACCEPT` taps the cross only (the pad's
  start has no hint of its own there); and the live pointer path (a real mouse
  on a footer, as against the drive's synthetic one) was not run on a desktop
  window.
- **Pure's selection screens under the ink-centred band, live.** The
  language picker's hover is confirmed; its second tap confirming was
  only exercised in `frontend/tests/pointer.rs`, because confirming there
  persists the language once the menus open. The ship and track rows take the same
  `RowInk` through `menu::Skin` but were only checked by
  `picker/tests.rs`'s `pures_listed_rows_...`. Boot Pure into a race and
  hover its ship list; if a row above the tip lights, `Skin::set_row_ink`
  is being measured off a different atlas than the one `Draw::Text` draws
  those rows with (`rows_face` in `Session::open_menus` today).
- **The frame loop's own composition has no test.** `session/frame.rs`
  gates the menu rows on `prompt_was_open` - the prompt state *before*
  `tick_prompt` - because a `Pointer` is a value nothing consumes, and
  every unit test drives one model at a time (`Confirm::pointer`,
  `Menu::pointer`). A `Session` needs a GPU, so the tick-of-closing case
  (click KEEP, and the row beneath must not fire) is asserted by reading
  the code rather than running it. A headless `--click` (below) would be
  the way to pin it.
- **2048 in PS TV mode.** Its cursor here is invented like the other four.
  `data/FE/Images/cursor.gxt` was checked first and is a 32x16 mark, the
  same shape as HD's strip-underline `cursor.gtf`, not a pointer - but
  whether the Vita build draws a pointer at all under PS TV is unread. No PS TV
  path was found statically, and `data/FE/Images/TV.gxt` (256x256, not looked
  at) is named by no XML or executable string: see
  `2048s-front-end-needs-controller-focus-on-every-screen.md`.
  If a real pointer turns up, it replaces `assets/cursors/2048.svg`.
- **Touch scrolling is built and unit-tested; the phone pass is the
  maintainer's.** Every drag-scrolled view (long `Menu` pages, HD's two hex
  grids, 2048's campaign map) scrolls through `oag_ui::kinetic` since
  2026-10-09: follow, flick, settle on an item, rubber band, tap-to-stop
  (menus.md "A mouse and a finger", selection-screens.md for the constants).
  Check on a phone: a flick on GRAPHICS coasts and rests on a row, a tap on a
  coasting list stops it without activating, a flick on HD Team Selection
  coasts across teams, and the 2048 map bounces off its edges. Menu pages
  move in whole rows because `Draw` has no vertical clip; a clip would let
  them follow the finger by the pixel. Pulse's `Grid Selection` pages by its
  arrows and takes no swipe; a swipe-to-page there is open.
- **HD's hex grids were retuned for phones on 2026-10-10 and not tried on one.**
  A drag pans only when the press began on a tile (`Pointer::press_at`), the
  grid follows 0.6 of the finger (`picker::pointer::DRAG_GAIN`), a flick is
  capped at 12 columns a second (`HEX_MAX_FLING`) and coasts with friction 3.0
  (`HEX_FRICTION`), all chosen (selection-screens.md has the table). The
  maintainer's phone pass decides whether those three constants need tuning;
  the window's DPI is not consulted, so the feel varies with screen size.
- **A pointer no longer scrolls a list under itself** (2026-11-27, menus.md
  "A pointer never moves a list under itself"), checked by unit tests and a
  headless drive on Pulse, not with a real mouse or a finger. For the phone
  pass: tap an edge row of GRAPHICS twice, and make HD's first tap after a pad.
- **The first tap after a pad acts in a headless drive** (2026-12-27, pad step
  then `touch tap`): Pulse CAMPAIGNS, Pure's main menu, HD's RECORDS, REPLAYS
  and RACE CAMPAIGN, and 2048's campaign map and HOME tiles each open on that
  tap. The one tap that does not open is HD's and Omega's RACEBOX or OPTIONS
  when the cursor is on another family: it reveals the attached rows first, on
  purpose (menus.md). No real finger or pad has been checked.
- **Headless captures cannot click.** `--press` drives buttons through the
  capture's own tick loop, but the pointer arrives only through winit
  events in `app/handler.rs`; a `--click X,Y` would need `capture::run` to
  build a `Pointer` per tick the way it builds an `Input`. The unit tests
  cover every model directly, so this is a verification convenience rather
  than a gap in behaviour.

## Next Steps

1. The Pure live pass above - five minutes with a window.
2. Decode `TV.gxt` and read what 2048's PS TV front end does with a pointer,
   before treating `2048.svg` as final.
