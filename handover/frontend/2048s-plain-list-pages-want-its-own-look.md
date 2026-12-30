---
status: parked
titles: [2048]
updated: 2026-12-30
summary: "OPTIONS draws as 2048's tiles; RACEBOX, MULTIPLAYER, MODS, REPLAYS and others are still plain lists there"
size: L (60)
difficulty: medium (60)
---

# 2048's plain list pages want its own look

OPTIONS is a page of tiles in the pause and in the front end (`docs/ui/pause-menu.md`, "2048";
`crates/ui-screens/src/options_hub.rs`). Every other page this build adds on 2048 is still the menu's own list. A design in
2048's style is approved for BUTTONS, RACEBOX, MULTIPLAYER, ONLINE, MODS and REPLAYS; its sheets hold disc art and stay on
the machine that drew them.

## Open

1. The hub's code links into the console builds, whose titles never draw it: 12.5 KB of memory on the PSP and 14.7 KB of
   code on the 3DS, measured. A cargo feature the consoles leave out would take it out again.
2. BUTTONS, RACEBOX (the design folds VARIANT into the team tile), MULTIPLAYER, ONLINE, MODS, REPLAYS: designed, not built.
3. RECORDS, the LAN rooms, LICENCES, BENCHMARK, TOUCH CONTROLS, REMIX and a mod's own page: no design yet.
4. The word under PILOT ASSIST is shrunk to its tile in German and Brazilian Portuguese and is small.
5. FRONT END STYLE on the HUD page has no value to show on 2048, in the list too. By the code the same holds on Pulse and
   Pure (not seen on screen). A row with no choice should hide: `FrontEndStyles` is missing from
   `ValueSource::hidden_unless_chooseable` (`crates/ui/src/menu/vocabulary.rs`), and the comment above the row in
   `assets/ui/menu.toml` still says it shows a single value. Only HD/Fury offers two.
6. The page was driven by pad, mouse and touch in tests; no real touch device was tried.
7. The pad focus of the disc's own OPTIONS panels in `nav2048` is unreachable: only `--original-menu` draws them, and it
   has no pad focus.

## Next Steps

Item 1 first, so no further page adds to the consoles. Then RACEBOX, the page most used.
