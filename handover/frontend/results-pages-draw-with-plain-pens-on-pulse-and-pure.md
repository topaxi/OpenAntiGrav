---
status: measure
titles: [pulse, pure]
updated: 2026-12-29
summary: "Pulse and Pure results draw without the title pen rule in the window but with it headless; the original is unmeasured"
categories: [frontend]
difficulty: easy (40)
---

# Results pages draw with plain pens on Pulse and Pure

The menu's text rules (`oag_ui_screens::shell::fonts::text_rules`: Pulse's bearing pen, Pure's snapped pen,
`docs/ui/menus-original.md`) reach the desktop's renderers through `boot::fonts::install_faces`.

- **Live window.** `crates/game/src/app/session/endrace/prefetch.rs` calls `install_faces` on the end race
  renderer only for `EndRaceDialect::Field` (HD, Omega). Pulse's results get no rule; Pure's
  (`endrace_pure.rs`) never calls it.
- **Headless.** `--menu-page` (`crates/game/src/capture.rs`, the `install_faces` call) applies the skin's
  rules to every still, `endrace-results` included. So Pulse and Pure results stills differ from the window.
- **Consoles** follow the live window: results pages lay plain (`paint_results` on the PSP,
  `results_listed` on the 3DS).

## Open

- Whether the original's results text follows the title's pen rule. `docs/ui/endrace-screens.md` holds no
  pen measurement. For Pure the law was read off `Text_BuildGlyphQuads`, the executable's text path
  (`docs/ghidra/functions/psp-pure-usa/menu-text-centring.md`), so results very likely follow it (inferred,
  not measured). Pulse's bearing pen was measured on menu pairs only.

## Next Steps

1. Measure glyph ink starts on the stored results frames (Pulse `results-02.png`, a Pure results frame)
   against plain and title-rule layout.
2. If they follow the rule, have `prefetch.rs` and `endrace_pure.rs` set `text_rules` and drop the ports'
   plain results paint.
