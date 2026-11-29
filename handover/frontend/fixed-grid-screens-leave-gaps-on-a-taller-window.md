---
status: ready-to-wire
titles: [2048]
updated: 2026-11-29
summary: "2048's disc front end still keeps the fixed grid on a window taller than it"
categories: [frontend]
---

# Fixed-grid screens leave gaps on a taller window

2026-11-28, the maintainer: "some screens that don't follow the native original resolution,
example the Pulse PSP end result screen on a 4:3 screen, has a gap on top and bottom, instead the
top and bottom should be properly aligned with the top and bottom of the actual viewport."

Landed for Pulse PSP and PS2 (menus, pickers, campaign, every end-race page, pause, loading),
Pure, HD and Omega menus and campaign, the disc chooser, and the HD, Omega and 2048 loading
screens (`edge` marks in their layout files). The rule, the per-setting answer (only under
`aspect = "free"`, `ps2` or a taller `w:h`) and the census are in
[`docs/ui/taller-windows.md`](../../docs/ui/taller-windows.md); the code is `oag_ui::bands`.

## Open

1. **2048's disc front end** (`TitleScreen`, `GameModeChoice`, the campaign map, drawn by
   `FrontendStage` and the `--screen`/`--until` capture path) is still centred in the window.
   Growing its backdrop is one call; moving its header and corner buttons needs the touch hit
   tests moved with them (they hit-test against the screen's layout, not the drawn list).
2. **Judgement to confirm:** 2048's own menu pages (our black list) now put the title on the top
   edge, away from the rows.

## Decided (team lead, 2026-11-29): stay as they are

- Centred cards and panels with nothing at the edges to move: HD's end-race, 2048's end pages,
  HD's, Omega's and Pure's pause screens, the results board Pure and Omega end a race on.
- The Pulse boot screens and Language Selection (black on black) and the boot intro movies
  (letterboxed video; filling would crop the picture).

## Next Steps

1. Wire item 1: `reach.content` over `FrontendStage`'s list and the capture's, skipping movies, then
   move chrome with its touch targets. About half a day, confidence 45.
