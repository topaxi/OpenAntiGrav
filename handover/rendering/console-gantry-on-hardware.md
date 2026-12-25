---
status: measure
titles: [pulse]
updated: 2026-12-25
summary: The consoles' start gantry and Zone countdown are compared in emulators; the card's cost on the PSP and both on a real 3DS are unmeasured.
---

# The consoles' gantry and countdown on hardware

## Open

- PSP: the card's cost (about 0.2 ms a picture, 430 ms of load, 400 KB of the lowest free memory)
  is measured in PPSSPP only (`docs/rendering/start-gantry.md`, "The console ports' gantry and
  countdown").
- 3DS: the Zone art and the countdown models have run in Azahar only; their cost a picture and
  their memory are not measured.

## Next Steps

1. Run a Single Race and a Zone race on each console and take the frame figures.
