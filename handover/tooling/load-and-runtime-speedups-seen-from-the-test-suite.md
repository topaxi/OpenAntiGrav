---
status: measure
titles: [all]
updated: 2026-11-24
summary: "Race-load effect of bounded peek, BC7, PSARC inflate and raycast broadphase unmeasured; Deck load runs"
categories: [gameplay, frontend]
---

# Load and runtime speedups seen from the test suite

Opened 2026-10-12 by the `test-trim` lane (maintainer's request): the test-time
work keeps running into costs the game pays too, at load or at runtime, that
barely move the gate on their own. They are collected here rather than lost in a
test-trim report. The test-side rule is in `CLAUDE.md`'s test-budget section;
the measurements are in
[`docs/architecture/workspace-layout.md`](../../docs/architecture/workspace-layout.md).

## Open

- Not measured in a race load or the game's frame time: the bounded `Archive::peek`, how many Omega race textures
  take the CPU BC7 path, the reused PSARC decompressor and the one-tree raycast broadphase
  (`docs/architecture/workspace-layout.md`, "The collision world's broadphase"). Which shipped archive the music
  listing peeks LZSS entries in, if any, is unchecked.
- **The broadphase walk itself** (`Bvh::visit`, about 30 % of an HD race's
  sweep after the folds; branch misses on about eighteen nodes a query) and the
  hull probes' `region`, whose ascending sort `raycast_all` needs. Already
  measured and dropped: a node holding its children's boxes, a branch-free
  `Aabb::overlaps`, batching `hover::sweep`'s two rays. Baseline 14.23 G cycles:
  a frame-pointer build of `oag-raceplay`'s `it_h_l` (recipe in
  `workspace-layout.md`, "What the `speed-plan` pass measured"), then from
  `crates/raceplay`, `OAG_SWEEP=1 OAG_SWEEP_DIFFICULTY=elite
  OAG_SWEEP_SEEDS=1-2 OAG_SWEEP_OUT=<file> taskset -c 0-5 perf stat -e
  cpu_core/cycles/u <it_h_l> --ignored --exact
  hd_eliminator_hud_ground_truth::sweep_race_length`, old and new binaries turn
  about (the same binary reads up to 1.4 % apart between sessions).

- **Archive walks that sniff by decompressing everything.** The test suite had
  this shape in a dozen places (`sblk`, `.vex`, `.pob` walks over `WADS2.WAD`);
  `crates/formats/tests/sblk_banks/` and `crates/vex/tests/wad_walk/` now sniff
  a few decompressed bytes first. The runtime loaders read by name or hash, so
  none was found in `src/` (`rg 'looks_like_bank|looks_like_particle_system'
  crates/*/src`), but `crates/tools/src/bin/oag-wad.rs`'s `sounds` command
  still decompresses every blob to find banks. 15 minutes to port the sniff.

## Next Steps

1. Measure the music listing on a PS2 image with `Archive::peek` before and
   after (the commit "Archive::peek decodes only the head of an LZSS entry"),
   and an HD and an Omega race load before and after the BC7 and PSARC changes
   (their commits name them), and record each under "Done". An hour.
2. Port the sniff into `oag-wad sounds`. 15 minutes.
3. Measure a race load and a frame's tick time before and after the world
   broadphase (`24d715ff0`, `658d4654b`). 30 minutes.
