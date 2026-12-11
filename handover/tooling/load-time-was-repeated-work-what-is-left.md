---
status: measure
titles: [all]
updated: 2026-12-11
summary: "Open: persisted pipeline cache unmeasured on Deck, S24 and Windows, Deck worker count, +23 % duplicate driver work, inline post pipelines"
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
  Deck's slowest Pulse stage was `own_shield`'s hull shells (0.5 to 1.1 s; built on threads since,
  the Deck not re-measured), Omega's is its `race-load` path (5.1 of 6.1 s), and the S21's is the Mali driver's shader
  compile (78 % of `race-build`, 13 of 13.7 s on Pulse PSP; 2048's press-to-loading-screen stage
  looked 215 to 410 ms slower on it and is device state, see the section). The section ends in ranked cuts for each
  device with the command that measures each.

- **The own-shield shells on threads are not measured on the Deck or on an idle machine** (`load-time.md`,
  "Fifteenth round": workstation at load 40, `livery and grid` 339 to 126 ms on Pulse PSP). Run that
  section's Deck command.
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
  **Pipelines on several threads: landed for the mesh pipelines** (`load-time.md`, "Fourteenth round"):
  cold `race-build` 5.8 to 1.8 s on Pulse, 9.6 to 2.9 s on HD Anulpha (-69/-70 %, six workers), warm 0.64 to
  0.22 s and 0.98 to 0.37 s, race pass GPU time and the frame's pixels unchanged.
- **What the threads cost on the Deck, unmeasured**: the driver does +23 % instructions when it
  compiles six at once (HD, 77.2 to 95.2 G) and the build's peak resident set grows (+316 MB Pulse,
  +238 MB HD at six). The Deck gets 4 workers (half its hardware threads). The S21 is measured
  (`load-time.md`, "The S21: pipeline workers at 0, 2 and 4, and a persisted pipeline cache"): 4 beats 2,
  +119 MiB peak on Pulse. Measure the Deck: the census route with `OAG_PIPELINE_WORKERS=0,2,4`
  interleaved (`scripts/vk-census/run.sh`), stage sum and `maxrss` from the run's `time` file.
- **The persisted pipeline cache is wired** (`load-time.md`, "The persisted pipeline cache"). Open: it is not
  measured on the Deck (RADV, expected to change nothing while Mesa's cache is warm), the S24's Xclipse
  driver or Windows; one of three HD second launches on the S21 still compiled for 490 ms and grew the
  file 1.95 to 2.04 MB (which pipelines: unknown); pipelines compiled after a race build's save reach
  the file only at the next one; where an HD first launch's transient memory peak comes from inside
  the driver is not shown (`heapprofd` on the profileable APK would). Measure: `--measure-race-load 2` twice on one install with
  `OAG_LOG_FILE_FILTER=warn,oag=debug`, then read the `oag_gpu::driver_cache` lines.
- **The S21's inline baseline moved** (Pulse PSP 13.7 s on `912d3e140`, 14.4 s on `60fd6a990`, both
  inline). Interleave an APK of each at `OAG_PIPELINE_WORKERS=0`.
- **The duplicate driver work** is inferred from the instruction count (131 pipelines are 91 SPIR-V
  modules), not read in Mesa. If it is a shared stage compiled twice, compiling the first pipeline of each
  distinct fragment stage before its siblings would recover part of the +23 %. Measure:
  `perf stat -e instructions:u` of the cold census route, base against the change.
- **`scene attachments` runs slower right after the workers** (Pulse 407 to 471 ms inline against 821 to
  824 ms after six workers, load 50): probably the driver's cache writes; measure at a quiet load.
- **The load asks for HD's craft pipelines early; Pulse's and the circuit's are not**
  (`load-time.md`, "Sixteenth round"). The craft pass (hulls, shells, weapon bodies from the
  staging on) runs where no later load step rewrites those models, so not on Pulse PSP or PS2
  (glow stamp, hull lights). Measured: -0.47 s workstation, -0.8 to -1.3 s Deck (HD cold); on
  the S21 a wash on a first launch and +0.16 to +0.42 s on every second launch; 2048 and Omega -0.24 and -0.33 s of compile stage. Open: (1) on the S21 the
  pass slows `race-load` (`pad models: read` 0.7 s off, 1.2 to 3.0 s on; on a second launch,
  where it saves nothing, by 0.15 to 0.25 s): gate it by core count or give it fewer or
  lower-priority workers there, measured with the S21 method in that section; (2) Pulse PSP: moving `pulse_psp::finish`'s glow stamp and hull lights ahead of
  the request would let the pass run there, ceiling 50 to 100 ms on the workstation and, scaled by
  HD's Deck/workstation ratio, near 0.09 to 0.28 s on the Deck; unmeasured; (3) the
  track, sky and pads are final only at the load's end, where an end pass measured nothing; (4) a
  load left or failed after the pass started keeps none of the kept cache's pipelines for the next
  race (the pass holds them); (5) Omega's cold peak is +400 MiB with the pass on;
  `early_pipelines_ground_truth` covers HD and Pulse PSP only.
- **Still inline**: the 38 to 48 pipelines of `oag-post`, `oag-fx` and `oag-render` per race (1 to 2 % of
  the driver time) and the `scene attachments` built after `Scene::new` (18 on Pulse, 0.25 s cold: the
  ghost and the mist). Moving `scene attachments` inside the scope is the next 0.25 s.
- **Per-material override constants as uniforms: measured, rejected.** `slots_present` alone costs +46 to
  +72 % of the race pass's GPU time and +8.9 % of an HD cold launch's instructions (-9.9 % on Pulse); the
  counterfactual for all model constants is -11 % (Pulse) and -20 % (HD) of the mesh pipelines. Do not
  reopen without a frame-cost number on the device in question.
- **HD Vineta K's `targets and shadow maps` step is a 1.7 s cold compile** (29 pipelines: the bloom chain's 16
  and the glass pass's 13 mesh ones). The glass pass is built inside the scene's scope, so its mesh
  pipelines now go to the workers too; not re-measured on Vineta K. Whether another circuit's targets step compiles is unread (the picker's
  `select` could not reach `06_Track`; `press left` reaches `09_Track`).
- **A second race on another HD circuit creates 44 mesh pipelines (4.6 s cold, 3.7 s the driver)**; 38 to
  48 pipelines of `oag-post`, `oag-fx` and `oag-render` are re-created every race (2 ms with a warm driver).
- **A Steam Deck run of the census** (the same `scripts/vk-census/` layer under `--drive`): the Deck's
  stage times, the driver's share and the thread count it scales over. The Deck is the maintainer's.
- **The cross-race fill's frame cost on a drawn frame** (the Twelfth round's open item) is measured
  headless and clean (no difference over 296 menu frames); a window on the Deck is not.

- **The sky reflection map beside `race-load` is not measured on the Deck** (`load-time.md`, "The sky
  reflection map is built during `race-load`": -18 to -23 % press to first frame with enhanced water on
  the workstation). Run that section's Deck command, which first reads the profile's `water` value.
- **`race-build` cannot start before `race-load` ends** (same section's table): every large stage needs
  the circuit. Overlapping it needs `Loaded` handed over in two parts (the circuit, then the effects,
  HUD and textures read after it: 150 to 300 ms on the workstation). Measure: the stage table's start
  column, `sky and pad models` end against `race-load landed`.
- **PS2 Pulse `16_Track` with enhanced water casts a map no draw reads** (the loader line says
  `enhanced water on 1 texture(s), 0 draw(s), 0 vertex(es)`): either the PS2 water entry misses its
  draws, or the cast should be skipped. Measure: `--race` on `pulse-ps2-eu.chd` with `water =
  "enhanced"`, grep that line, compare the PSP's `1 draw(s), 75 vertex(es)`.

## Next Steps

- Measure the persisted pipeline cache on the S24 and the Deck (the bullet above); measure the Deck's worker
  count.
- Take the ranked cuts of `load-time.md`'s "Ranked next cuts": on the Deck Omega's `race-load` path;
  on the S21 fewer distinct pipelines on HD and 2048.
- If a load-time budget is ever set, `zlib-rs` is the next cut to take; the
  identity test that proved it is described in `load-time.md`.
