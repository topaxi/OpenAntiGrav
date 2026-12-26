---
status: parked
titles: [pulse, pure]
updated: 2026-12-26
summary: "A race needs about 44 MB and a PSP-1000 gives about 24; only worth it inside the one build, no plan chosen"
size: XL (40)
difficulty: hard (50)
---

# The PSP-1000 has half the memory a race needs

Low priority, after the menus, the weapon effects and the speed work.

**Rule:** one build that detects the model. On a PSP-1000 it may load slower, run slower or look
simpler. If the model needs a build of its own, it is deferred or dropped from the supported list.

## Open

| Memory | MB |
| --- | ---: |
| PSP-1000 in all (later models have 64) | 32 |
| what a game gets of it | about 24 |
| our program ([its thread](the-psp-program-carries-code-no-psp-race-uses.md)) | 17.9 |
| a race on 16, highest point: 33.2 free before the launcher loads, 7.0 at the lowest | about 26 |

The race figures are from a real PSP-3000, eight craft with sound, on 2026-12-26. The original is one
game in a 3.8 MB file, and its data is laid out for the graphics chip on the disc. Ours unpacks the
data into the shared form and builds the chip's form from it.

**Not all of the program has to be loaded.** The processor has no address translation, so nothing is
paged in by itself, but the firmware loads and unloads modules. The port could split:

1. **A small start program and modules**: it detects the model, loads the launcher and menu, unloads
   them before a race and loads the race module. Needs clean borders, and every module carries its own
   copy of the common code.
2. **Two programs in one download** that start each other: the menu saves the choice and starts the
   race, which returns. Simpler, with a pause at each change (about 10 MB/s from the card).

The program must fit before it can detect anything, so shrinking it comes first. The race's data alone
is larger than what the model gives: the hard half is drawing the circuit from the disc's own layout,
which also lowers the memory traffic that slows the later models.

## Next Steps

1. Shrink the program (the other thread).
2. Measure how much code a race alone needs, then choose between the two splits.
3. Write a memory plan for a race in what is left; stop here if it does not add up.
4. Test on a PSP-1000 that runs homebrew.
