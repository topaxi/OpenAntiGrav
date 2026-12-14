---
status: ready-to-wire
titles: [pulse, pure, 2048]
updated: 2026-12-14
summary: "Bare-row menus cut a value at 200 units with room free to its left (2048 shows UNITY SQUARE as TY SQUARE)"
size: S (60)
difficulty: easy (60)
---

# Menu values are capped with room free

## Open

`oag_ui_screens::marquee::apply` holds every right-aligned value to `MAX_WIDTH` (200 of 480 units)
whatever the label beside it takes. On the bare-text rows with a large face, a value is cut with
most of the row empty: 2048's RACE page shows `TY SQUARE` for `UNITY SQUARE` and `isar2048\3` for
`Feisar2048\3`; CONTROLS shows `ACE / Z / Y` for `BACKSPACE / Z / Y` on Pure, 2048 and Pulse PS2.
Reproduce: `oag-game IMAGE --menu-page race|controls|pilots --screenshot P`.

Separately, on Pulse's settings pages the focused row's help line, and the MUSIC page's disc path,
are drawn over the row below.

## Next Steps

1. Let a value use the room right of its own row's label (measure the label, as `fit_labels`
   measures the value), keeping 200 as the floor.
2. Read where the original puts the help line before moving it.
