---
status: ready-to-wire
titles: [2048]
updated: 2026-11-30
summary: "2048 race load, attract still and weapon tips built; open: own tip row, first-load rows, cell panel, real Vita draw rate"
size: S (50)
difficulty: easy (60)
---

# 2048's race load is not the screen HD draws

HD's and Omega's loading screens are done (`docs/formats/hd-loading.md`, `docs/formats/omega-loading.md`). 2048's race
load is built (below). What the original draws is now fully read and confirmed against
three Vita3K captures: `docs/ghidra/functions/vita-2048-eu-v104/race-load.md` (operands, tables, the meter's law with
live numbers) and `docs/formats/2048-loading.md` (the summary). Omega is closed: its state 5 has no caller
(`docs/ghidra/functions/ps4-omega-eu/loading-screen-start.md`), so this is a 2048-only build.

## Open

Built (lanes `vita-race-load-wire` and `race-load-2048`, `docs/formats/2048-loading.md`, "What is built"): the box, meter and
law, the launched event's card with the game tip (weapon-pad rows included), the mode page and slide, and the attract
demo's still. What is left:

1. **The event's own tip row**: `GameTip_Pick` (decompiled again 2026-11-30) adds row 2 for button shape 8, row 4 for shape 4,
   else the class row, and class 3 is row 6 for shapes 5 and 6 and row 7 (time trial) otherwise. Ours picks the class by the
   card's `EventIcon` (`loading/card.rs`, `tip_class`), so every timed event adds row 6 and shapes 4 and 8 add the race or
   class row. Needs the shape (and the class) on the `EventCard`; `campaign2048::event_card` already reads `M_BUTTONSHAPE`.
   Also the online row 27 in place of 29, once an online event draws a card.
2. **Tip rows of a profile**: the first-load rows (steps 1 and 2: a counter at profile `+0x325a2` showing the controls row of
   the `Motion Sensor` setting for the first two loads, and one flag a class, `+0x325a3..7`, `TutorialsActive`), and the
   controls diagrams (rows 34 to 36, `0x8106d3ce` unread).
3. The prototype challenge's mode page (`Tut_Proto_Event_<team>_0/_1`), the HD and Fury cells' own panel
   (`CampaignEventCard_DrawCellPanel`), and the multiplayer "waiting for" page.
4. Which loader step each `LoadingScreen_SetCeiling` caller is (this build's stages 1 to 3 stand for 0.75, 0.95, 0.98),
   `mode+0x188` (the divisor of the race manager's rate), and a real Vita's draw rate.
5. **Restart and next race**: `0x8115f09a` (the `InGame Restart` and next-race path) calls `LoadingScreen_Start(4)` then
   `SetRate(0.5)`. Ours no longer loads on RACE AGAIN or RESTART RACE
   ([endrace-screens](../../docs/ui/endrace-screens.md), "RACE AGAIN without a load"), so the original's restart load
   screen is not shown there; NEXT RACE and the cases that still load draw the box and meter with no card.
6. The backdrop: the original draws the blurred campaign map behind the card (whether it is also behind the demo's still is unread); a launch here
   draws the `White2048` ground.
7. The session hand-over (`follow_launch` to `Stage::race_loading`) was checked by the compiler and by a capture that
   presses Launch on the real front end (`--loading-card`); a windowed campaign launch was not watched. The attract demo's
   load **was** watched in a windowed `--demo` run.
8. **No frame of the original's demo load** exists, so the still is checked against the operands only
   (`race-load.md`, "The mode test"). The controls stills of a mode on the HD lineage are not drawn.

## Next Steps

1. The event's own tip row (item 1), an hour: put the button shape on `EventCard` and add rows 2, 4 and 7 to the pick.
2. The first-load rows of a profile (item 2), which needs a counter and per-class flags persisted in the profile.
