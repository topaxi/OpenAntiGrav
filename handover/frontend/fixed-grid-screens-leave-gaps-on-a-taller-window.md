---
status: ready-to-wire
titles: [2048, hd, omega]
updated: 2026-11-29
summary: "2048's disc front end and HD/Omega laid-out loading chrome still keep the fixed grid on a window taller than it"
categories: [frontend]
---

# Fixed-grid screens leave gaps on a taller window

2026-11-28, the maintainer: "some screens that don't follow the native original resolution,
example the Pulse PSP end result screen on a 4:3 screen, has a gap on top and bottom, instead the
top and bottom should be properly aligned with the top and bottom of the actual viewport."

Landed for Pulse PSP and PS2 (menus, pickers, campaign, every end-race page, pause, loading),
Pure, HD and Omega menus and campaign, and the disc chooser. The rule, the per-setting answer
(only under `aspect = "free"`, `ps2` or a taller `w:h`) and the census are in
[`docs/ui/taller-windows.md`](../../docs/ui/taller-windows.md); the code is `oag_ui::bands`.

## Open

1. **2048's disc front end** (`TitleScreen`, `GameModeChoice`, the campaign map, drawn by
   `FrontendStage` and the `--screen`/`--until` capture path) is still centred in the window.
   Growing its backdrop is one call; moving its header and corner buttons needs the touch hit
   tests moved with them (they hit-test against the screen's layout, not the drawn list).
2. **HD's and Omega's laid-out loading screens** grow their backdrop and keep their title and bar
   centred (`loading/layout.rs`): the layout file would need to say which of its elements are
   chrome.
3. HD's end-race and 2048's end pages are centred cards, HD's, Omega's and Pure's pause screens
   centred panels, and the results board Pure and Omega end a race on a centred panel: nothing at
   the edges to move. The boot intro movies are letterboxed video. Not a gap unless the maintainer
   says so.
4. **Judgement to confirm:** 2048's own menu pages (our black list) now put the title on the top
   edge, away from the rows.

## Next Steps

1. Wire item 1: `reach.content` over `FrontendStage`'s list and the capture's, skipping movies, then
   move chrome with its touch targets. About half a day, confidence 45.
2. Wire item 2 with a per-element anchor in the loading layout TOML. A few hours, confidence 50.
