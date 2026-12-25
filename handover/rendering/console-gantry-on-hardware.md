---
status: measure
titles: [pulse]
updated: 2026-12-25
summary: The consoles' start gantry and Zone countdown are compared in emulators; the PSP card fix and all costs are unseen on consoles.
---

# The consoles' gantry and countdown on hardware

## Open

- PSP: whether the card painted in the frame's own buffer and copied out leaves the top of the
  picture clean on the console is not seen yet (PPSSPP cannot show it).
- PSP: the card's cost (about 0.2 ms a picture, 430 ms of load, 400 KB of the lowest free memory)
  is measured in PPSSPP only (`docs/rendering/start-gantry.md`, "The console ports' gantry and
  countdown").
- 3DS: the Zone art and the countdown models have run in Azahar only; their cost a picture and
  their memory are not measured.

## Next Steps

1. On the PSP, race a circuit with a gantry: the top of the picture stays clean, the board counts
   right each time it comes into sight, and `result-menu.txt` holds the
   `start gantry: video memory` line.
2. Run a Single Race and a Zone race on each console and take the frame figures.
