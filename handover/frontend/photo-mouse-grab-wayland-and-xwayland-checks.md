---
status: blocked-maintainer
titles: [all]
updated: 2026-11-29
summary: "Photo mode drag grab: check Wayland raw motion for doubling, and the confined re-centring on Xwayland/gamescope (the Deck)"
categories: [frontend]
---

# Photo mode's mouse grab: two checks a person has to make

The mouse's grab in photo mode and the replay viewer is described in `docs/ui/photo-mode.md`,
"The mouse's grab". Where only `Confined` is offered the cursor is re-centred each tick, run on
X11 under Xvfb. What that run cannot reach is below.

## Open

1. Check Wayland: a 200 px EXPOSURE drag from 33% by a human on a Wayland session should read
   about 61%. About 85% would mean Wayland's locked raw motion doubles as X11's does.
2. Check Xwayland (a Steam Deck in desktop or gamescope mode, or any Wayland desktop with
   `WINIT_UNIX_BACKEND=x11`): a drag longer than the window keeps turning, with no jump. If
   Xwayland ignores the cursor move, the look stops at the edge as before. If it moves the
   cursor and reports no position event for it, the first motion after would jump.

## Next Steps

1. A person with a Wayland session and a Deck, about 15 minutes (confidence 60).
