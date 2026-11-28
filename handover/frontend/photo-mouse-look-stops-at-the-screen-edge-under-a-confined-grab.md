---
status: ready-to-wire
titles: [all]
updated: 2026-11-29
summary: "Photo mode mouse look stops at the window edge where the grab falls back to Confined (X11, the Deck); re-centre each tick"
categories: [frontend]
---

# Photo mode mouse look stops at the screen edge under a confined grab

2026-11-29, lane `photo-mouse-review`, reviewing the mouse controls of photo mode and the replay
viewer (`docs/ui/photo-mode.md`).

## What exists

- A drag that looks or pans asks winit for `CursorGrabMode::Locked`, then `Confined`, then none
  (`crates/game/src/app/pointer.rs`, `handler.rs`). Where only `Confined` works (X11, so the Steam
  Deck's desktop and gamescope sessions), the cursor stops at the window edge, and so does the look.
- X11 reports raw motion twice under a grab; the review measured it and kept the reading that
  turns a 200 px EXPOSURE drag from 33 % into about 61 %. Whether Wayland's locked raw motion also
  doubles is unchecked: a 200 px drag there reading about 85 % would mean it does.

## Open

1. Under `Confined`, re-centre the cursor every tick of a held drag (`Window::set_cursor_position`)
   and take the motion from the re-centred delta, so the look never stops at the edge. Restore the
   cursor where the press began on release, as `Locked` does.
2. Check Wayland: the 200 px EXPOSURE drag above, by a human on a Wayland session.

## Next Steps

1. A sonnet lane, 1 to 2 hours (confidence 50): the re-centre under `Confined`, a pointer unit
   test that a drag past the edge keeps turning the camera, and an X11 run under Xvfb.
