---
status: measure
titles: [pulse]
updated: 2026-12-25
summary: "Pulse menus: Back must run the page zoom in reverse (measured, ready to wire); the curve is invented (30), absent on picker pages; footer leftovers"
---

# Pulse menus: the page transition and the footer

Layout, bars, ticker, faces, the settings page shape and the selected row's 1.1 s pulse are built.
Evidence and the ranked side-by-side: [menus-original.md](../../docs/ui/menus-original.md), "What
still differs, ranked". The per-widget fade is linear (`Widget_UpdateTransitionFraction`,
[race-box-screens.md](../../docs/ghidra/functions/psp-pulse-usa/race-box-screens.md), "The
per-widget fade is confirmed linear").

## Open

- **Back runs the zoom in reverse in the original, ours plays forward for both** (menus-original.md, "The
  transition"): the page left shrinks and fades, the one arriving shrinks in from larger. Ready to wire:
  `PageChange` (`crates/game/src/app/menu_stage.rs`) needs to know the change was a step back.
- **The page transition.** The original zooms the outgoing page up while fading it and the next one
  up from smaller, 14 to 15 presented frames at 30 Hz. Ours draws only the arriving half on menu
  pages, and nothing on the campaign and picker pages.
- **The easing curve is invented** (confidence 30, `Tween::eased`, `crates/ui/src/anim.rs`). The
  outgoing page's alpha is 0.55 eleven frames in, where a linear disable ramp predicts 0.267, so the
  page zoom is not the widget fade. No function that computes scale is found.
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

0. Wire the reversed zoom for a step back (pad, keyboard, pointer), with a test of both directions.
1. Fit the curve from `scripts/psp-menu-transition-burst.py` (scale and alpha per frame). To settle
   the alpha gap, break on `StateMachine_TransitionTo` (`0x0889123c`) before pressing and read each
   outgoing widget's `+0x64` and `+0xbe` for the first 3 or 4 frames.
2. Draw the transition on the campaign and picker pages.
