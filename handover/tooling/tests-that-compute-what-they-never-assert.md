---
status: measure
titles: [all]
updated: 2026-11-30
summary: "Open: mesh census read count, the fixed cost of a spawned oag-game, and the drive demo --demo question for the maintainer"
categories: [tooling]
size: S (30)
difficulty: easy (30)
---

# Tests that compute what they never assert

Opened 2026-11-16 by the `scout-test-work` scout (maintainer's question: which
tests do work their assertion never reads). Method: the slowest tests of the
2026-11-13 full `test-data` gate (12,519 tests, the lead's log), the bodies of
about 40 distinct functions read in full, the rest from their headers and call
counts.

Times are the gate's wall seconds from 2026-11-13, not CPU. Savings are
**estimates** (confidence 20 to 40), not measured. Re-time a row before its lane
starts. Commit `6c39eed76` (test-tail-4) touched none of the files named in
rows 5 and 6, but later commits touched some of them.

Not repeated: the tests named as done (`hd_eliminator_hud_ground_truth`,
`pilot_assist_levels`, `omega_original_ai`, `vita_2048_original_ai`,
`hd_ai_craft_laws`, `spawn_heading` HD slice, Omega replay tick-zero, `speed_plan`).
Repeated disc setups belong to `disc-tests-that-repeat-one-setup.md`; tests that
could move down the dependency tree to `tests-that-could-move-down-the-dependency-tree.md`
(other scouts' threads, if they have landed). Not repeated from
`docs/architecture/workspace-layout.md`, "Measured and not done": the probe test
(`hd_env_probes_ground_truth`), the PS2 track export, and the Omega normal-map
census's parallel loop.

## Rows 1 to 4: landed

The four tests (Omega laps per class, slipstream pad odds, both `split_grid`
tests, the launch-boost law) read the simulation half (`race::load_sim`), so they
load no art. Do not redo them with `ribbon: true`. User instructions before and
after, as recorded when they landed (2026-11-25): Omega laps 161 to 3 G,
slipstream pad odds 151 to 6 G, launch boost 168 to 17 G, each `split_grid` test
140.4 to 6.1 G (the batch totals are in `docs/architecture/workspace-layout.md`,
"Test-data suite measurements").

Re-measured on main `65bf3aaa1`, 2026-11-30, each test binary alone (24 hardware threads,
`perf stat -r 3 -e instructions:u,task-clock <binary> --ignored --exact <test>`,
load average 21 to 23, so the wall times carry that load):

| test | user instructions | wall |
| --- | --- | --- |
| `a_2048_era_circuit_runs_the_original_s_laps_per_class` | 2.51 G | 0.17 s |
| `its_share_of_the_pad_draws_...` | 4.07 G | 0.38 s |
| `one_person_starts_last_on_every_title` | 4.28 G | 0.33 s |
| `two_people_start_on_the_last_two_rows_on_every_title` | 4.28 G | 0.32 s |
| `every_title_flies_a_launch_boost_and_names_its_source` | 15.16 G | 1.13 s |

Each still fails when its claim breaks (temporary product edits, reverted):
`laps_by_class: None` in `oag_omega::race` (3 laps for 4), the loaded pickup odds
times ten (the share leaves its band), the opponents' branch of
`rank_from_back` returning `ship - people` (both `split_grid` tests), `people`
forced to one there (the two-person test only), and the inherited `<StartBoost>`
line reworded.

## Row 5: landed

`hillside_rain_frame_ground_truth` runs one `oag-game` per mod: a `--drive`
script launches the race through our menus with `--track-file` and `--seed`
(without the seed a menu launch draws its own race and the tick 6,000 frames
differ), and shoots ticks 6,000 and 9,000. Assertions unchanged. Measured
2026-11-30, the two test binaries spawning the same `oag-game`, `perf stat -e
instructions:u,task-clock <binary> --ignored --exact <test>`, three
interleaved rounds each, medians, one-minute load average 2.7 to 4.3:

| | before (4 processes) | after (2 processes) |
| --- | --- | --- |
| user instructions | 125.3 G | 77.2 G |
| user CPU | 9.77 s | 7.04 s |
| wall, test alone | 9.78 s | 7.64 s |

The row's premise was wrong: `--screenshot` draws one frame, so the 6,000 shared
ticks were simulation only (about 3.6 G a process). The saving is two process
loads, less what the front end adds to each drive.

- Drive frames are not byte-equal to the old `--race` ones: at most 0.1 % of
  pixels differ by more than 8 of 255 in any channel (many more by less in the
  rain frame), so the printed values moved: sky saturation 0.202 to 0.087 (was
  0.088), luminance 0.752 to 0.545 (was 0.544), flare patch 0.433 to 0.229 (was
  0.236).
- It still fails when its claim breaks (temporary edits, reverted): `sky_grey`
  forced to 0 ("the sky greys"), `set-sun`'s alpha scale skipped ("the sky
  darkens"), the sky greyed whenever a module is loaded ("a lap before the final
  one differs"), and `--seed` removed (the same).
- The race depends on the working directory: from the repository root the game
  finds `data/cache/dlc` and the field changes. The test runs from
  `crates/game`, where it does not, as the old route did.

## Open

6. **`crates/mesh/tests/omega_normal_map_ground_truth.rs::omega_circuits_bind_the_normal_map_their_programs_decode`** (60.8 s), with `psp2_twin_blend_ground_truth` (30.2 s) and `omega_transparency_ground_truth` (27.9 s and 26.4 s)
   - Unread work: each `psp2::build` gets a closure that calls `read_path` on each
     texture it names (`every_circuit_binds`, `build`). No memo spans models, so a
     texture shared by many circuits is decompressed once per circuit. The census
     reads only the bound and unbound counts.
   - Not the same lever as `workspace-layout.md`'s "parallel loop", which concerns
     the decode and wall time. A read memo saves CPU but is still unmeasured.
   - Change: a test-side memo from texture path to bytes, shared across the models
     of one test.
   - **2026-11-22:** the cost was not the texture reads. Each model build re-scanned
     every material file's GCN programs once per planner (60,504 scans of 895 files);
     `gcn::memoised` now scans each once per build, and `oag-bytes` builds at opt-level 2:
     the normal-map census 243 to 48 CPU-s alone, `psp2_twin_blend` 109 to 37
     (`workspace-layout.md`, "The byte readers at opt-level 0"). The texture-read memo
     stays open, with smaller stakes.
   - Saving: low confidence (20). Only the read share is saved.
   - Check: first count reads against unique paths with a counter in a scratch
     copy. Build the memo only if repeats are more than half the calls. Run the
     count under `systemd-run --user --scope -q -p MemoryMax=8G -p MemorySwapMax=0`,
     since the memo can hold gigabytes across 25 Omega models.

7. **`crates/game/tests/drive_ground_truth.rs::any_input_in_a_demo_returns_to_the_main_menu`** (23.4 s), **later**
   - Unread work: four `--drive` runs, each waiting out the authored idle minute
     (`PULSE_IDLE_TICKS = 60 * 60`, line 872) before the demo.
   - Change: enter the demo with `--demo` for three of the four inputs. This is a
     claim change, not a cut: the exit path may read how the demo was reached.
     The `--demo` path also skips front-end state, and the assertion reads
     `page=main`.
   - Saving: estimate 8 to 12 CPU-s.
   - Check: a maintainer decision, then the same assertions.

8. **The fixed cost of a spawned debug `oag-game`**
   - A `--race --screenshot` of Hillside on Pulse costs 27.7 G user instructions
     and 2.09 s at `--ticks 1`, against 33.1 G and 2.71 s at `--ticks 9000`
     (measured 2026-11-30, three runs each, one-minute load average about 6).
     Every test in the `gpu-vram` group pays the load once per process.
   - Command, from `crates/game` (the working directory decides whether
     `data/cache/dlc` is found), with `M` a directory holding only a copy of
     `assets/mods/examples/hillside` and the XDG variables pointed at a fresh
     directory:

     ```sh
     OAG_MODS=$M perf stat -r 3 -e instructions:u,task-clock:u -- \
       ../../target/debug/oag-game ../../data/images/pulse-psp-eu.chd --race \
       --mode single_race --opponents --no-audio --no-soundtrack --no-effects \
       --track-file $M/hillside/tracks/hillside.track.toml --size 960x544 \
       --ticks 1 --screenshot $M/frame.png
     ```

   - Unprofiled. `perf record` one run before choosing a lever.
   - Saving: unknown (confidence 20).

## Checked, no cut (so nobody re-looks)

- **`launch_boost`'s second load of `pulse-psp-usa.chd`**: the loop's first row
  loads the disc the `psp` reference already holds. Reusing it took the test from
  15.157 G to 15.111 G user instructions (45 M, 0.3 %; five runs each, spread
  under 0.01 %) and moved no wall time past its noise (about 1.0 s, load average
  8 to 13). Measured 2026-11-30 and not landed.
- **`omega_gnf_ground_truth` slices** (eleven tests, 24 to 32 s each, plus the
  patch and front-end tests): the base level is decoded twice (`decode` and
  `decode_bc7_level`), but `base == drawn` is the claim. The level-1 box filter is
  the second claim. Full-size decode of every entry is what `decoded` and
  `corrupt` count. No cut without weakening.
- **`omega_wem_ground_truth`** shards and the embedded census (19 to 36 s): `silent`
  and `decoded` count every ATRAC9 decode. No cut.
- **`trackfile_ground_truth`, the Pulse PS2 round trip** (53.1 s): the second
  `to_parts` (byte stability) and the art proof are asserted. Cross-ref the doc's
  "measured and not done" entry.
- **`mp4_movie_ground_truth::the_intro_cache_is_lossless`** (34.4 s): the 90-frame
  ffmpeg reference and the cache are the claim. The proof PNG at frame 60 is not
  asserted, but it is one frame, under a second, and the test documents it as the
  human artefact.
- **`ballisticng` `the_workshop_tracks`** (33.9 s): already one shared walk. The
  texture decode feeds a count assertion, and a split would parse 32 bundles twice.
- **`replay_viewer_ground_truth::a_recorded_race_is_watched_and_a_mismatch_is_shown`** (31.5 s):
  the viewer must reach the end of the pose track, which is asserted
  (`end[0] == end[1]`).
- **`pause_menu_ground_truth::hd_screens::an_eliminator_race_resumes_with_its_flip_intact`** (31.6 s):
  three game runs. The plain run is the hash reference at tick 460, and the flipped
  run is the claim. No shared prefix.
- **`mod_shader_frame_ground_truth::hd_shows_the_road_further_on_in_its_float_target`** (28.6 s):
  the claim is decided at tick 1,022, so there is nothing to stop early. The `off`
  run feeds two frames with different cameras, which one process cannot do.
- **`net` `extract_ground_truth`** (full grid, one lap, first circuit): already
  `tick_sim_only`. The art copy is the mechanism under test, so `ribbon` would test
  a different extraction.
- **`net` `a_lan_host_is_found_joined_started_and_raced_by_two_over_real_sockets`**
  (41.7 s): the 35 s idle sleep is the claim (QUIC keep-alive past its 30 s idle
  timeout). The 16.7 ms pacing sleep per tick looks removable, but the host runs on
  wall-clock confirmations; removing it risks the `matches > 200` assertion.
- **`hd_opponent_variant_ground_truth::every_opponent_flies_its_own_variants_handling_not_the_players`** (23.5 s):
  a hoist of the `own` map saves nothing. Each player faces opponents with its own
  family suffix (`""`, `_c1`, `_n1`), so the team keys do not overlap across the
  three players. The load already has `ribbon: true`.
- **`hd_bomb_blast_ground_truth`**: done 2026-11-23, one test per frame and the 0.67 s
  frame drawn once (5 game runs to 4). **`photo_mode_ground_truth`**: frames are the
  claim; no cut found on reading.
- **`gxt_ground_truth` census** (24.9 s): `rgba.len()` is asserted, so the decode
  is read. A header-only check would weaken it.

## How to measure a row

- Per test, alone: `perf stat -r 3 -e instructions:u,task-clock <test binary>
  --ignored --exact <name>` from the crate's directory, with the load average
  recorded. Instructions hold still under load; wall time does not.
- For the drive row, count ticks per run before and after, then time the test.
- Gate: `just test-data-affected` with the assertion unchanged.

## Next Steps

1. Count the mesh census reads (row 6) under the memory cap before any memo.
2. Maintainer: whether the drive test may enter its demo with `--demo` (row 7).
3. Profile the load of one spawned `oag-game` (row 8).
