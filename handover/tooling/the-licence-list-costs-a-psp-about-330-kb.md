---
status: ready-to-wire
titles: [pulse, pure]
updated: 2026-12-26
summary: "Bake the PSP's licence list into plain records at build time: it and its reader cost about 330 KB of program"
size: S (40)
difficulty: easy (50)
kind: debt
---

# The licence list costs a PSP about 330 KB

## Open

The PSP's program is loaded whole, so EXTRAS > LICENCES costs race memory all the time. The list
(`assets/ui/licences-psp.toml`) is 220,668 B, and its reader with the TOML instances only it
needs about 109 KB of code. On `07_Track` with sound at a console's memory size (the test word
`console`, PPSSPP) the lowest free memory in the race is 0.54 MB under the build without the
OPTIONS and LICENCES pages.

With them in, a restart on Sinucit, Modesto Heights and Citta Nuova V takes the picture reload
(the largest free block is under `RESTART_ROOM`), which before only Chenghou did. All four load
and restart twice; the first picture after a restart stays around 0.85 s in the emulator.

## Next Steps

1. Bake the list at build time into plain records (`scripts/gen-licences.py` writes what
   `crates/ui-screens/src/licences.rs` reads), so no TOML is parsed on the device.
2. Measure the lowest free memory on `07_Track` again, and restart the three circuits to see
   whether they keep their pictures.
