---
status: parked
titles: [pulse, pure]
updated: 2026-12-27
summary: "A race needs about 28 MB and a PSP-1000 gives about 25; about 3 MB and some reserve are missing, no plan chosen"
size: XL (40)
difficulty: hard (50)
---

# The PSP-1000 has too little memory for a race

Low priority, after the menus, the weapon effects and the speed work.

**Rule:** one build that detects the model. On a PSP-1000 it may load slower, run slower or look
simpler. If the model needs a build of its own, it is deferred or dropped from the supported list.

## Open

| Memory | MB (1,000,000 B) |
| --- | ---: |
| what a game gets on a PSP-1000 (24 MiB, [memory map](../../docs/ghidra/memory-maps/psp-pulse-usa.md)) | 25.2 |
| what a game gets on the later models (17.9 program + 33.2 free, 2026-12-26) | about 51 |
| lowest free in a race on 16, 2026-12-27 | 23.5 |
| so the program and a race together, at the highest point | about 28 |

The race figures are from a real PSP-3000, eight craft with sound. On 2026-12-26 the same sum was about
44. The highest point while a race loads, the larger circuits and Pure's are not measured against this
limit. The original's data is laid out for the graphics chip on the disc. Ours unpacks the data into
the shared form and builds the chip's form from it.

**Not all of the program has to be loaded.** The processor has no address translation, so nothing is
paged in by itself, but the firmware loads and unloads modules. The port could split:

1. **A small start program and modules**: it detects the model, loads the launcher and menu, unloads
   them before a race and loads the race module. Needs clean borders, and every module carries its own
   copy of the common code.
2. **Two programs in one download** that start each other: the menu saves the choice and starts the
   race, which returns. Simpler, with a pause at each change (about 10 MB/s from the card).

The program must fit before it can detect anything, so shrinking it comes first. If the splits and the
smaller savings do not add up, the hard half is drawing the circuit from the disc's own layout, which
also lowers the memory traffic that slows the later models.

## Next Steps

1. Shrink the program (the other thread).
2. Measure how much code a race alone needs, then choose between the two splits.
3. Write a memory plan for a race in what is left; stop here if it does not add up.
4. Test on a PSP-1000 that runs homebrew.
