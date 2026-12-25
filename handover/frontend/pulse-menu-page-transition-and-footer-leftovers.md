---
status: measure
titles: [pulse]
updated: 2026-12-25
summary: "Pulse menus: the page alpha curve is invented (30), picker pages draw no transition; footer leftovers"
---

# Pulse menus: the page transition and the footer

Layout, bars, ticker, faces, the settings page shape and the selected row's 1.1 s pulse are built.
Evidence and the ranked side-by-side: [menus-original.md](../../docs/ui/menus-original.md), "What
still differs, ranked". The per-widget fade is linear (`Widget_UpdateTransitionFraction`,
[race-box-screens.md](../../docs/ghidra/functions/psp-pulse-usa/race-box-screens.md), "The
per-widget fade is confirmed linear").

## Open

- **The page transition is missing on the campaign and picker pages**, the Main Menu to Grid
  Selection pair included.
- **The page's alpha curve is unmeasured** (ours `t * t`, confidence 30, `Tween::eased`). The outgoing
  page is 0.55 eleven frames in, where a linear disable ramp predicts 0.267.
- **Page zoom and dropped presses are unchecked on Pure, HD, Omega and 2048** (they keep our own zoom,
  forward both ways, and take presses mid-change).
- **The selected row's pulse shape between its endpoints is invented** (a raised cosine; period and
  peak are measured).
- **The ticker draws unclipped past its strip** while a focused row's value is overflowing and
  scrolling: the renderer has one clip slot and the marquee wins (`menu_stage/footer.rs`). Skip the
  ticker then, or add a second slot.
- **The live window's ticker has not been looked at**, only `--menu-page` stills.
- **Footer and picker details:** the profile tag's face and colour are not checked against the
  original; the ship panel's `<` `>` arrows are both lit where the original dims both (as of
  2026-10-08).

## Next Steps

1. Fit the alpha: break on `StateMachine_TransitionTo` (`0x0889123c`) before pressing and read each
   outgoing widget's `+0x64` and `+0xbe` for the first 3 or 4 frames.
2. Draw the transition on the campaign and picker pages.
