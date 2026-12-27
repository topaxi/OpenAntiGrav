# Disc picks: the few disc tests a branch runs before it reports

`just test-data-picks` (`scripts/disc_picks.py`) names the disc test files that match a
branch's diff most directly, prints a `cargo nextest` filter and an estimate, and runs them
with `--run`: it builds them, then runs them under the shared gate lock (never wrap it in
`flock` or call it from inside a gate). It does not replace the lead's `test-data`: it finds the common miss before a
merge does. Measured 2026-12-22.

## What it chooses

Candidates are the disc test files (`#[ignore]`d or `*ground_truth*`) inside what
[`affected.py`](affected-gate.md) selects. Each is scored by what it shares with the diff's
code lines (tests, docs and comment lines left out):

- identifiers it uses, the rarer across test files the more;
- words of its own name found in the changed paths and identifiers;
- a string it asserts that holds a fragment of a format string beside a changed source (a
  pinned report line);
- its title against the diff's titles (HD, 2048 and Omega share assets, so they count for
  each other), and a bonus where it pins a count;
- a file the branch itself changed goes first.

A change to `crates/mesh/src/`, `crates/mesh-render/src/` or a `.wesl`/`.wgsl` shader there
takes every test file that calls `model_digest::` first, over the budget if need be: the
digests of `model_digests.tsv` move with what a build hands the renderer, and such a test
shares little text with the diff. Before this (2026-12-27) a one-line change to
`mesh/material.rs` left `hd_water_ground_truth` among the matches that did not fit. A change
in `crates/rcs` or `crates/vex` alone does not force them.

The best of the rest are taken while the estimate (`gpu-vram` seconds over the cap, the rest over 8) is
under 180 s; the rest that matched are named. `--run` with nothing to run (an empty diff, as
when the base contains `HEAD`, or no matching test) exits 3 and says which. It runs at most 8
tests at once (`NEXTEST_TEST_THREADS` overrides): at the machine's default count the picks
outgrew a 20 GiB memory scope. Times come from the newest
`target/test-data*.log` of any worktree. A test file left out below a taken one is left out
of the filter too.

## Measured: past misses replayed

Each row is a branch whose merge turned a disc test red, or needed a pin moved afterwards,
replayed on its own head with the same code (a scratch clone, today's logged times). "Tune"
rows were available while the scoring was written; "held out" rows were run once, after.
"Rank" is the red test file's place among all that matched.

| set | branch (what went red) | named | rank |
| --- | --- | --- | ---: |
| tune | 2048 lap voices (`15b08d7ccf`, Omega's cue count 44 to 45) | yes | 10 of 800 |
| tune | 3D dynamic resolution (`d83a29d789`, `stereo_drs`) | yes, see below | 1 of 801 |
| tune | 2048 vertex clocks (`b292b2ee86`, model digests) | yes | 29 of 595 |
| tune | micro-tiled BC1 (`5f499b94dd`, normal-map census) | **no** | 320 of 552 |
| tune | projectile cage (`b961370ab2`, plasma timeout) | yes | 4 of 388 |
| tune | 2048 map pad focus (`6a00ccc5d4`, boot and focus) | yes, both | 2, 1 of 488 |
| tune | Pure roster (`5315535289`, HD icon list) | no: test not on the branch | |
| tune | 2048 intro MP4 (`f839bd5beb`, boot note) | no: test not on the branch | |
| held out | flag blend (`b3fd1ba560`, model digests) | yes | 44 of 634 |
| held out | vertex-clock glow (`f47cee4e98`) | yes | 4 of 595 |
| held out | 2048 crowd (`99575a3c75`, two censuses) | yes, both | 9, 3 of 594 |
| held out | HD launch boost (`33899a6370`, two scene tests) | **no** | 392, 231 of 546 |
| held out | AI nose to tail (`285ca8305d`, three tests) | yes, all | 5, 2, 4 of 491 |
| held out | campaign editor (`6833ae2b3`, a menu walk) | yes | 13 of 351 |
| held out | HD Plasma cues (`4e588745`) | yes | 1 of 82 |
| held out | aspect ratio default (`551720c5cd`, shadow picture) | **no** | 279 of 778 |

- **11 of 16 branches** name a red test (5 of 8 tune, 6 of 8 held out).
- Two misses cannot be had from a branch: the red test arrived from another lane, so only
  the merged tree shows it.
- Two hits are on tests the branch had edited itself (`stereo_drs`, AI nose to tail), which a
  member runs by name anyway. Without those and the two above: **9 of 12**.
- A selection took 1,110 to 1,440 estimated test-seconds, 17 to 122 files (152 to 709 tests),
  and 1 to 5 s to compute. Old trees hold tests today's logs do not name, each counted as
  20 s: up to 68 of 152 tests (Plasma cues), 67 of 197 (Pure roster) and 41 of 307 (intro
  MP4), so those three rows were chosen under a partly invented budget. For scale, a few dozen of some 600 matching files is about one in
  ten.
- The lap-voices selection run on the present tree: 586 tests passed in **147 s** on 6 cores
  (`taskset -c 0-5`, load 23 to 41, `gpu-vram` 6), after a 5 min 46 s cold build of its test
  binaries. `test-data-affected` cost a lane 10 to 17 minutes.

## What it cannot find

- **A change with global reach and no shared name**: a default (aspect ratio, launch boost)
  that moves a tick count or a picture elsewhere. Only running the tests finds it.
- **A format change read through many layers** (BC1 untiling): the census that counts it
  shares too little text with the diff to make the budget.
- **A test another lane added.**
- **A failure that depends on the machine.** `stereo_drs` went red because two PSP titles
  draw inside budget at render scale 200 on a 16 GiB AMD card. The pick names it; whether it
  goes red depends on where it runs.
- Disc tests written inside `src/` (not under `tests/`) are not candidates.
