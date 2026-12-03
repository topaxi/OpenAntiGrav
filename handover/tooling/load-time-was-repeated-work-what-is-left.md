---
status: measure
titles: [all]
updated: 2026-12-03
summary: "Cold first race is 87 % the driver's compile: create pipelines on several threads (est. -65 % at 4); uniforms rejected; Deck, S21 unmeasured"
---

# Load time was repeated work; what is left

The 2026-10-07 profile cut the HD race load from 7.9 s to 1.9 s (15.2 s to 3.5 s
on a Steam Deck) and the PS2's from 2.3 s to 1.1 s by removing repeated work (PSARC path index, a per-load
read memo, the gantry clock's per-vertex sampling, per-material texture
decodes, a single-threaded CHD read). Every number, the method and the
negative results are in
[`load-time.md`](../../docs/architecture/load-time.md). No SIMD was written:
nothing left in the profile is a loop it would pay for.

## Open

- **Inflate is still 42% of HD's load and 36% of 2048's**, now of distinct
  data. `zlib-rs` measured -9.3% (HD) and -6.7% (2048), byte-identical over
  30,102 entries, and was not taken under this lane's 10% bar for a new
  dependency in `oag-formats`. Block-parallel inflate (PSARC blocks are
  independent 64 KiB streams) was not tried: it would add load threads on top
  of the CHD split, unmeasured on the Deck.
- **2048's PVRTC decode and `.gxt` twiddle, Omega's GNF untile**: 28% and 12%
  of their loads, one texture at a time. A parallel decode needs the reads
  (serial, `&mut Archives`) split from the decodes, and the texture sink's
  uploads kept on the loading thread in order.
- **A read memo hit copies its bytes** (about 3% of HD), because
  `oag_mesh::mesh::rcs::Textures` returns an owned `Vec<u8>`.
- **The slow devices are measured** (`load-time.md`, "On a Steam Deck and a Galaxy S21"): the
  Deck's slowest Pulse stage is `own_shield`'s hull shells on the one `race-load` thread (0.5 to
  1.1 s), Omega's is its `race-load` path (5.1 of 6.1 s), and the S21's is the Mali driver's shader
  compile (78 % of `race-build`, 13 of 13.7 s on Pulse PSP; 2048's press-to-loading-screen stage
  looked 215 to 410 ms slower on it and is device state, see the section). The section ends in ranked cuts for each
  device with the command that measures each.

- **A Pulse PSP race launch after the Eighth round** (`load-time.md`, 9.06 G user
  instructions): pipeline creation 41 % (the declined `wgpu-hal` stage cache), CHD LZMA
  20 %, the soundtrack threads' first opens 17 %. Two small cuts are unmeasured: the race
  disc's CHD map decoded twice (main thread by absolute path, `music-survey` by a relative
  one, about 1 %) and 226 hunks decompressed more than once on the main thread (a hunk LRU,
  about 0.7 %). Measure: `perf stat -x, -e instructions:u` on the frame-pointer build of
  `load-time.md`'s "Method", `--race --screenshot <png> --ticks 1 --no-audio`, interleaved
  five runs.
- **The foliage worker** (`load-time.md`, Eighth round item 3: the switch to depth no longer
  stalls the frame; the pipelines compile on a worker, 120 to 139 ms on the workstation) is not
  measured on a Steam Deck (4 cores): switch SCENERY SORT to depth in a paused race there, resume
  at once and read the frame times while the worker runs.

- **A cold first race is the driver's compile** (`load-time.md`, "Thirteenth round"): 108 pipelines and 73
  SPIR-V modules on Pulse, 131 to 144 and 91 to 97 on HD, 86 to 87 % of the race-build's 6.2 to 9.9 s
  is thread CPU time inside `vkCreateGraphicsPipelines` on the workstation (warm driver 0.7 to 1.2 s).
  **Create the pipelines on several threads** is the cut (arithmetic on the measured per-pipeline times:
  -65 % at four threads, -74 % at seven): not prototyped. Measure: a prototype creating the track
  drawable's 32 pipelines on K threads, with `scripts/vk-census/` under it for the driver's time; then the
  same on the Deck (4 cores) and the S21 (the Deck and S21 runs of `load-time.md` give the stage times to beat).
  The `pipeline_cache` scope is thread-local and has to become shared first.
- **Per-material override constants as uniforms: measured, rejected.** `slots_present` alone costs +46 to
  +72 % of the race pass's GPU time and +8.9 % of an HD cold launch's instructions (-9.9 % on Pulse); the
  counterfactual for all model constants is -11 % (Pulse) and -20 % (HD) of the mesh pipelines. Do not
  reopen without a frame-cost number on the device in question.
- **HD Vineta K's `targets and shadow maps` step is a 1.7 s cold compile** (29 pipelines: the bloom chain's 16
  and the glass pass's 13 mesh ones). Building the glass pass's pipelines on the same threads, or at
  Ship Select, is where it goes. Whether another circuit's targets step compiles is unread (the picker's
  `select` could not reach `06_Track`; `press left` reaches `09_Track`).
- **A second race on another HD circuit creates 44 mesh pipelines (4.6 s cold, 3.7 s the driver)**; 38 to
  48 pipelines of `oag-post`, `oag-fx` and `oag-render` are re-created every race (2 ms with a warm driver).
- **A Steam Deck run of the census** (the same `scripts/vk-census/` layer under `--drive`): the Deck's
  stage times, the driver's share and the thread count it scales over. The Deck is the maintainer's.
- **The cross-race fill's frame cost on a drawn frame** (the Twelfth round's open item) is measured
  headless and clean (no difference over 296 menu frames); a window on the Deck is not.

## Next Steps

- Prototype pipeline creation on several threads (the Thirteenth round's rank 1), measured with
  `scripts/vk-census/`, before any persisted cache or uniform work.
- Take the ranked cuts of `load-time.md`'s "Ranked next cuts": on the Deck the own-shield shells on
  threads, then `race-build` overlapping `race-load`; on the S21 a persisted pipeline cache
  (`dependency-upgrade-benefits-not-yet-applied.md`) and pipelines created on several threads.
- If a load-time budget is ever set, `zlib-rs` is the next cut to take; the
  identity test that proved it is described in `load-time.md`.
