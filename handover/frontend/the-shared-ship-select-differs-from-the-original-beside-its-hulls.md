---
status: ready-to-wire
titles: [pulse]
difficulty: easy (60)
updated: 2026-11-30
summary: "Shared Ship Select: original shows Back alone, opens both seats on one team; ours adds Confirm and offsets seat 2"
size: S (60)
---

# The shared Ship Select differs from the original beside its hulls

The hulls match the original on Assegai and Auricom (`docs/ui/selection-screens.md`, "The original
on two pads"). The same capture shows differences around them.

## Open

- The footer: the original draws `Back` alone on `Team SelectionSplit`; ours draws `Confirm` and
  `Back`. The page authors `NavigationButtons="2"` (`docs/architecture/menus.md`, the census).
- The opening team: the original opens both halves on the first row of a fresh profile; ours opens
  seat 2 on the next team (marked chosen in the doc). What a stored team does there is not measured.
- The dim `skin` arrows are darker in the original than our 0.35 alpha. Not measured.

## Next Steps

1. Honour `NavigationButtons` on the split picker's footer. The PSP borrows the page, so it takes the
   same (`oag_ui_screens::picker::borrow`).
2. Measure the opening team with a stored team picked in single player (and two different last picks
   in split), on the original.
3. Then open the seats as measured, and update the "Chosen, not measured" paragraph.
4. Measure the arrows' grey on the original (single-player Team Selection too) before changing 0.35.

The original is reached with `pcsx2-drive.py boot --two-pads`
(`docs/reverse-engineering/pcsx2-debugger.md`, "A second controller port").
