---
status: blocked-hardware
titles: [pulse]
updated: 2026-12-28
summary: "The PSP plays Pulse's menu film in PPSSPP; its decode time, page rate and music underruns on a real console are not measured"
size: XS (80)
difficulty: easy (80)
---

# The PSP menu film is not timed on a console

## Open

`ports/psp/race/src/film.rs` plays `Backdrop.PMF` behind the menu pages
(`ports/psp/README.md`, "The menu film"). In PPSSPP the menu holds 60.1 pictures a second.
The emulator's times say nothing about the console, and it does not model the drawing chip's
time: the film is a full-screen 16-bit quad under every page, in place of a 32-bit still, on
pages that already take most of a picture.

`result-menu.txt` holds the figures after 600 pictures of a menu visit and again on leaving
it: page rate, decode mean and worst, pictures shown and skipped, music underruns.

The New 3DS's H.264 decoder (`mvd:std`) is not used; Azahar registers its commands with no
handlers, so only a console can try it.

## Next Steps

1. Run a player's build from the card on a real PSP, stay on the main menu for 20 s, start a
   race, and read `result-menu.txt`.
2. Look at the campaign cells and Ship Select pages, which had the least time to spare.
