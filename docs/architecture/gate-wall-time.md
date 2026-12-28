# Gate wall time: what the lock is held for

A member's gate and the lead's batch gate run one at a time under
`$HOME/.cache/oag/gate.lock` (`.claude/skills/oag-drive/SKILL.md`, "Serialise
gates with `flock`"). With four or five members gating, a gate spends most of
its life waiting for the lock, so the useful number is how long each holder
keeps it. This page records what a hold is made of, what moved work out of it,
and how to read the log that now records every hold.

## The log

`scripts/gate-run.sh RECIPE` appends one tab-separated row per run to
`$HOME/.cache/oag/gate-times.tsv` (no header):

```
when  worktree  recipe  waited_s  held_s  prebuild  exit_code  load_1min  failed  early_s
```

`prebuild` is `none` (no prebuild: the lock was free, or the recipe has none),
`done` (the prebuild finished while the gate waited) or `stopped@Ns` (the lock
came first and the prebuild was stopped after N seconds), or one of the two
states of a run that never took the lock: `early` (`just gate-early` failed) and
`clippy-red` (the prebuild's clippy failed). `load_1min` is the load average when
the lock was taken. `failed` names the recipes that failed, comma separated
`early_s` is how long `gate-early` took (rows before 2026-12-16 lack both). Summarise it:

```sh
mlr --tsv --implicit-csv-header label when,worktree,recipe,waited,held,prebuild,rc,load,failed,early \
  then stats1 -a count,mean,p50,max -f waited,held -g recipe ~/.cache/oag/gate-times.tsv
```

`lead-test-data` takes the lock per slice itself and does not write the log; its
per-slice wait and run time are in its own output.

## What a hold is made of

Measured on this workstation (24 threads) with a probe edit to `oag-render`
(`pub fn` appended to `lib.rs`; `affected.py` selects `oag-render` and four
packages above it), two commits after the last build, before `gate-run.sh` existed:

| step | lock wait | hold | made of |
| --- | ---: | ---: | --- |
| `just gate-affected` | 916 s | **152 s** | compile in three profiles, `check-web`, `check-guests`, the quick tests (54 s and 44 s of test run) |
| `just test-data-affected` | 1,216 s | **598 s** | a 43 s debug build, then 2,068 tests in 552 s |

Compiling is most of `gate-affected` and little of `test-data-affected`.
`gate-affected` builds four things that share no artefacts: the clippy cone
(`lint`, `check-ballisticng`, `check-extensions`), the quick test cone
(`test-affected`, `check-schemas`, the two feature sets), the browser module
(`check-web`, its own target directory and a rebuilt std) and the mod guests
(`check-guests`, their own target directories). Each cold, one after the other,
at load 50 to 70 with a warm `kache`: workspace clippy 81 s, `oag-net` clippy
9 s, ballisticng clippy 45 s and build 42 s, extensions clippy 26 s and build
31 s, `check-web` 66 s, `check-guests` 38 s, the workspace quick build 45 s.

A new commit made it worse: `oag-net`'s build script embeds the commit hash
(`crates/net/build.rs`), so every commit rebuilt `oag-net` and everything that
links it, once per profile. In the `test` profile alone that is `oag-net` and
`oag-game` (59 s wall, 282 CPU-s at load 55, nothing else changed).

## What changed

- **`scripts/gate-run.sh`** runs a gate recipe under the lock (`flock -o`, so
  the file descriptor does not leak into children) exactly as before, and
  while the lock is busy it runs `just gate-prep` (`affected` scope for
  `gate-affected` and `test-data-affected`, `full` for `check`) at idle
  priority (`chrt -i 0 ionice -c 3 nice -n 19`): the same clippy, nextest
  `--no-run`, `check-web` and `check-guests` commands as the recipes, so the
  gate finds every artefact built. Nothing but the mod guests' own tests runs.
  Within one terminal it sits below the lead's `nice -n 10`; across terminals it
  does not ("`nice` does not cross terminals", below; checked with `ps` on a real prebuild: every `rustc`,
  `clippy-driver` and `cargo` is in the idle class and in the prebuild's process
  group; only `kache`'s resident daemon, which restores cached units, keeps its
  normal priority). When the lock is taken the prebuild is stopped (a
  half-built cargo is safe to stop) and the gate finishes the rest at its own
  priority (stopping the process group left nothing behind and the next `cargo`
did not wait for a build-directory lock); a free lock is taken at once with
nothing prebuilt. An interrupted
  `gate-run.sh` stops its prebuild (the whole process group, until it is empty),
  signals a recipe that holds the lock through its own process and exits only
  once the recipe is dead, so the lock is never free while the recipe runs.
- **`OAG_GIT_HASH` and `OAG_BUILD_DATE` are fixed** for a `gate-run.sh` run, as
  `scripts/test-data.py` fixes them, so a new commit no longer rebuilds
  `oag-net`'s cone. No test reads the hash or the submodule pins beyond
  `oag-net`'s own self-consistency test; `just test-data` already ran every test
  with the fixed value. What this costs: a member's own `cargo build` or
  `just play` (hash unset) and a gate (hash fixed) rebuild `oag-net`'s cone when
  one follows the other in the same worktree, as the dev build and the gate
  did after every commit before. That rebuild now happens in the prebuild
  while the gate waits.
- **`just gate-prep`** is the prebuild, with the feature lists of
  `check-ballisticng` and `check-extensions` shared as justfile variables. A
  prebuild that falls behind a recipe costs the lock a little compile and never
  a wrong answer.
- **`just gate-early` runs before the lock is asked for**, for `gate-affected`
  and `check`: every check of theirs that compiles nothing, in parallel ("`nice`
  does not cross terminals", below, for its priority). A failure ends the run with that exit code and a row
  with 0 waited and 0 held. It removes nothing from the locked run, which runs
  the whole recipe again on the tree as it is then. `check-gate-run` fails if
  `gate-early` lists a recipe that `gate-affected` or `check` does not.
- **A red clippy step of the prebuild ends the wait** (`prep-cargo` writes the
  marker `OAG_GATE_PREP_RED` and stops), but only if the tree (commit, tracked
  changes, submodules, untracked files) is still the one the prebuild started on.
  Otherwise the gate queues and judges the new tree. Any other prebuild failure
  is left to the gate.
- **`just check-gate-run`** (offline, about twenty seconds) holds the behaviour
  above against a stand-in `just`, `git` and a private lock.

## Measured

Same probe, same worktree, two commits later (`oag-render` again), through
`scripts/gate-run.sh`; the prebuild finished before the lock came:

| | before (`flock -o ... just <recipe>`) | after (`scripts/gate-run.sh <recipe>`) |
| --- | ---: | ---: |
| `gate-affected` hold | 152 s (load 35) | **89 s** (load 57), prebuild done |
| `test-data-affected` hold | 598 s (load 4), of which a 43 s build | **559 s** (load 8), prebuild done; 2,068 tests, suite 557 s against 552 s |
| the pair | 750 s | **648 s** |
| lock wait, `gate-affected` | 916 s | 1,354 s |
| lock wait, `test-data-affected` | 1,216 s | 2,156 s |

One run each, at different loads, so read the first two rows to a few tens of
seconds; the waits are other members' holds and say nothing about the change
(the queue held two to five gates throughout). Where the time went is in the
logs of the same runs: the ten cargo builds that finished inside the
`gate-affected` hold before sum to 358 s (they overlap, as the recipe's
dependencies run in parallel) and compiled 33 units; the nine that finished
inside the hold after sum to 42 s and compiled 5 units, 35 s of it one quick
build of the `-p` selection that the first prebuild did not cover (it now does,
`just prep-cargo`). `test-data-affected` fell by its build only: 43 s and 34
units before, 0.3 s and none after, with the same 2,068 tests and a suite time
within the noise. A hold with nothing selected, everything prebuilt, was 51 s
(this branch's own gate), which is the quick unit tests' 49 s.

The hash pin, on a branch where only HEAD moved (an empty commit), builds in the
same worktree at load 41 to 87, wall seconds and `oag-*` units recompiled
(`kache` warm, so a unit whose inputs were seen before restores in about a second):

| profile | hash unset | hash fixed |
| --- | ---: | ---: |
| `lint` (clippy, `--workspace --all-targets`) | 23.3 s, 2 units | 0.8 s, 0 |
| `test` (quick, `--no-run`) | 36.4 s, 2 units | 0.9 s, 0 |
| `test-data` (debug opt-level 2, `--no-run`) | 45.3 s, 2 units | 1.2 s, 0 |

The first build after the setting changes recompiles the two units once (1.4 s
here, restored from `kache`); the unset side never has anything to restore,
because every commit is a new hash.

## What the test-data hold is

A member's `test-data-affected` is bound by the `gpu-vram` group, not by CPU.
In the 2,068-test run above, 321 tests are in the group and their summed time
is 1,788 s: at the cap of 4 that is 447 s of the 552 s of test wall clock, and
the load average sat at 4 to 14 on a 24 thread machine while it ran. Replaying
that run's durations through a 24 slot scheduler with the cap gives 514 s with
the queue as it was, 506 s with every group test first and 719 s with them last,
so queue order buys at most 8 s: the floor is the group's summed seconds. Per
group module the most seconds are `campaign_cursor_ground_truth` (210 s in 33
tests), `drive_ground_truth` (193 s, 24), `pause_menu_ground_truth` (186 s, 26)
and `net_rejoin_ground_truth` (113 s, 3); a typical test is one launch of
`oag-game` at 6 to 8 s. The lead's four slices are close to it too: 181 to
210 s of wall clock against 118 to 133 s of group floor and 100 to 120 s of
CPU floor per slice (the four slice logs of the lead's `just lead-test-data` on
2026-11-23: wall clock from each `Summary` line, group seconds from the test
names against `.config/nextest.toml`'s `gpu-vram` modules).

Less group time, not a different order, is what shortens these holds: fewer
launches per test, a launch that starts faster (`docs/architecture/load-time.md`),
or a larger cap (the cap exists for an 8 GiB card). The replay above did not
model `threads-required`, and a test that holds several of the group's slots
changes the answer: see "A heavy test starves the group" below.

### What a launch costs (second round)

A launch of the game is 0.9 s alone for a menu test and 2.7 to 4.4 s for one
that races, and the group's summed seconds are those launches' CPU under
contention: the gate's mean of 6.4 s per `campaign_cursor_ground_truth` test is
2x its mean at the cap alone. So the launch's CPU is the lever, not only its
critical path. The profile, the table of phases and the two changes that came
out of it (a pool of opened CHD handles, a faster PSARC path digest: user CPU
of a campaign-cursor run 243 s -> 171 s) are in
`docs/architecture/load-time.md`, "A scripted launch".

### Third round

Three more changes to the launch (`docs/architecture/load-time.md`, "Third round"),
by user instructions of the whole module at the gate's profile:

- The parsed PSARC manifests are shared by every open of the same bytes: a menu
  launch 4.85 G -> 3.24 G, a race launch 20.5 G -> 18.9 G.
- The drive's `config` step switches `controls.menu_back` from any screen, so
  `campaign_cursor_ground_truth` (1,753 G -> 1,141 G, wall 60 to 70 s -> 42 s) and
  four `footer_hint_ground_truth` tests (671 G -> 545 G) launch once, not once
  per choice. The last per-choice launches followed on 2026-11-28 (the two modules'
  user CPU 75.8 -> 69.4 s, summed test seconds 83.1 -> 77.3; `load-time.md`, same
  section). No test loops a launch over MENU BACK any more.
- Measured and not changed: the race build's pipeline compile (a disk pipeline
  cache adds about 1 % over mesa's own shader cache, which already takes a racing
  launch from 65.7 G to 24.0 G instructions, and naga's work runs before it; one module per stage 1.5 to 2 %), the PS2 music read.
- Measured and not changed (`load-time.md`, "Fifth round"): SPIR-V written at build time
  and passed through. naga is about 31 % of a race launch's instructions, but 29 of it is
  the mesh pipelines, whose override constants exist only at run time; what a build-time
  blob reaches is 1.6 %.
- Measured and not built (`load-time.md`, "Sixth round"): resolving the override constants
  once per distinct stage and handing `wgpu` the IR, no `unsafe`. Race walk -6.2 %
  (22.01 -> 20.63 G user instructions), bare race launch -8.6 %, one frame byte-identical;
  under the 10 % bar. naga 30.0.2 hands the resolved module back with its overrides arena
  still filled, which makes `wgpu-hal` resolve it again (+4.3 % worse) until it is cleared.

## A heavy test starves the group

Measured 2026-12-14. Nine member `test-data-affected` logs of that day (2,500 to
3,800 tests, 920 to 1,160 s) all show the same shape: the `gpu-vram` group's tests
finish in the first fifth of the run, then for about half of the run (48 to 52 %
of the completed tests) no group test finishes at all, then the rest of the group
(about 500 tests, 2,100 s of summed time) runs alone at four wide while the other
twenty threads idle. The wall clock was the group's floor plus the rest's, not
the larger of the two (`gantry-off-states` 1,082 s against 724 + 364).

The cause is `threads-required`. A test that needs four of the group's slots
(the Omega race loads) also needs four of the run's threads free at one moment.
Queued mid-run, it finds the group busy; as group tests finish, nextest gives
each freed thread to the next queued test that fits, so four threads are never
free together until the queue is empty, and every group test queued behind it
waits too. The first group test after the gap was
`campaign_return_2048_ground_truth::omegas_2048_event_returns_to_the_map_over_its_chooser`
(`threads-required = 4`), alphabetically right after the last group test before
it. A toy crate (sleep tests: 8 one-second group tests, one of four slots, 24
more, 240 half-second others, `-j 8`) reproduces it: 23.1 s against a 19.1 s CPU
floor; with priority on the heavy test 19.6 s, and with priority on the whole
group but not first on the heavy test still 23.1 s.

Two changes in `.config/nextest.toml`:

- **The tests that hold several slots start first** (`priority = 100` for the
  four-slot ones, `99` for `net_hosted`/`net_rejoin` at two). At the front of the
  queue every thread is free, and each heavy test frees exactly what the next
  one needs. Nothing about concurrency changes, so the 8 GiB budget is as before.
- **Every test outside the group runs at `nice -n 10`** (a nextest wrapper script,
  still experimental in 0.9.152, unix only). With the group no longer stalled,
  its games ran beside the CPU-heavy decode and simulation tests and got 15 %
  slower (summed group slot-seconds 2,682 to 3,074), which is the run's floor.
  The group's filters are repeated as `as-is` wrapper rules ahead of the
  catch-all; `just check-test-groups` fails when the two lists differ.

The lead's four slices (`just lead-test-data`, full suite, same partition),
the branch with both changes against the lead's own run on `main` before them,
interleaved slice by slice between 22:00 and 23:20 on 2026-12-14 (load 6 to 48
across both, other members' prebuilds and a render bench running beside them):

| slice | before (`main` 63657c8b2) | after (both changes) |
| ---: | ---: | ---: |
| 1 | 282 s | 222 s |
| 2 | 313 s | 271 s |
| 3 | 327 s | 275 s |
| 4 | 344 s | 261 s |
| sum | 1,267 s | **1,030 s** (-19 %) |

Seconds are each slice's nextest `Summary`; all 16,163 tests passed in both.
The before run's slice 4 shows the stall (48 % of its completions with no group
test among them); no after slice does.

**nextest is pinned to 0.9.152**, the version these runs used, because wrapper
scripts are experimental and may change or be renamed in a later release.
`.config/nextest.toml` sets `nextest-version = { required = "0.9.152" }` and CI
installs exactly that version (`taiki-e/install-action@v2`, `tool: nextest@0.9.152`;
run locally under `act`, it installs 0.9.152). An older nextest refuses the file
loudly: 0.9.90 exits 96 with "unknown experimental features defined" before
running anything, so the wrapper is never silently ignored. No newer release
existed to try (0.9.152 was the newest on crates.io on 2026-12-14); moving past it
is a deliberate bump of both pins after checking that the `nice` rules still apply
(a non-group test reads its own nice value from `/proc/self/stat`).

Same tree (`59769155d` built once), the same selection (what `scripts/affected.py`
picks for a one-line `oag-render` change: `oag-game`, `oag-net`, `oag-view` in
full, `oag-raceplay` and `oag-render` in part, 2,703 tests), each arm under the
gate lock with no other gate holding it (others queued), the config passed with
`--config-file`, start times from nextest's JUnit report:

| arm | wall (nextest `Summary`) | group slot-seconds | group floor at 4 | group idle | load at start |
| --- | ---: | ---: | ---: | ---: | ---: |
| before (`main`'s config) | 861 s | 2,682 | 671 s | 150 s, alone from 240 s on | 11 |
| heavy tests first | 772 s | 3,074 | 769 s | 10 s | 37 |
| heavy first, others at nice 10 | **685 s** | 2,729 | 682 s | 0 s | 17 |

All 2,703 passed in each. One run per arm, so read them to a few tens of seconds;
the shape (group idle time, slot-seconds back to what the group costs alone) is
the evidence, and the last arm sits on its group floor. What is left is that
floor: four games at a time. Less of it needs fewer launches or a larger cap; the
workstation's GPU has 16 GiB, but the cap exists for an 8 GiB card and a cap
change was not checked there (`nobby` did not answer).

Fewer launches, first one: `render_bench_ground_truth::no_input_changes_an_hd_benchmark`,
the group's longest test, launched a third game identical to its quiet run only to
read the stats heading and the flyby length; both are asserted on the quiet run's
log and result now (same assertions; changing the expected flyby length turns it
red). Alone, `cargo nextest run -p oag-game --run-ignored only -E
'test(render_bench_ground_truth::no_input_changes_an_hd_benchmark)'`: 114 s to 76 s
(load 35 to 56 during both).

Second (2026-12-15): five tests of `pause_menu_ground_truth` launched the game
twice where the second launch replayed the first one's script and went on (HD's
PILOT ASSIST and GHOST lists, Omega's two lists, 2048's tile page and RESTART
question). Each is one launch now that pauses the race again, with the states
split at the second pause (2048's tile rows are read off the first pause of the
run that goes on to quit). Same assertions; a wrong expected value on either side
of the split turns all five red. The module goes from 55 launches to 50 and from
2,243 G to 1,983 and 1,973 G user instructions (-12 %, two runs each, `perf stat
-e instructions:u` over `cargo nextest run -p oag-game --run-ignored only -E
'test(pause_menu_ground_truth::)'`). Its summed test seconds moved with load
more than with the change (221 and 353 before, 215 and 179 after), so read the
gate's wall as about 10 s shorter at most.

Third (2026-12-15): `photo_mode_ground_truth`'s motion-blur test, the module's
slowest, launched a second game that replayed the first one's race to abandon one
shot. The first run now ends by starting a shot, expecting it under way,
abandoning it and still holding six files (without the abandoning input it holds
seven; without the shot the expectation fails). The test goes from 274.4 G to
227.4 and 227.5 G user instructions (-17 %) and from 31.5 and 31.0 s to 27.9 and
27.8 s alone.

The other tests of `drive` and `photo_mode` with two or more launches compare the
processes (a control race against a visit, quality profiles, two exit paths), so
one launch would drop what they assert.

## The cap follows the free memory

Measured 2026-12-15 on the 16 GiB workstation card (AMD, 16,368 MiB; the processor's
512 MiB integrated GPU sits beside it). Selection: 276 `oag-game` tests, the `pause_menu`,
`drive`, `photo_mode`, `campaign_cursor`, `render_bench`, `split_screen`,
`omega_campaign_screens`, `shield_shell_scroll`, `net_rejoin` and `net_hosted` modules
plus the two other Omega families that hold four slots (`omega_hull_sh_ambient`,
`campaign_return_2048::omegas`). Each arm is one `cargo nextest run --config-file COPY -p oag-game
--tests --run-ignored all` under its own hold of the gate lock, the cap set in a copy of
`.config/nextest.toml`, the arms interleaved (4, 6, 8, 4, 6, 8), the card's
`mem_info_vram_used` sampled each second. All passed; no log holds `Out of Memory`.

| cap | run | wall | load at start | peak VRAM (MiB) |
| ---: | ---: | ---: | ---: | ---: |
| 4 | 1 | 617 s | 23 | 7,884 |
| 4 | 2 | 526 s | 37 | 11,469 |
| 6 | 1 | 359 s | 40 | 9,070 |
| 6 | 2 | 313 s | 42 | 7,823 |
| 8 | 1 | 271 s | 4 | 13,449 |
| 8 | 2 | 248 s | 54 | 8,358 |

The machine was shared (other members' builds) and the power profile was not recorded per arm:
the workstation's standing profile is power-saver, and a switch to balanced happened during these
arms, so some ran under each. Read the ratio, not a second, and repeat under power-saver before
trusting an absolute: cap 6 is
0.58 and 0.60 of cap 4's wall clock, cap 8 0.44 and 0.47. The peak is the whole card, other
processes included, and moves by 5 GiB between two runs of one cap, so it bounds nothing
by itself; the worst seen at 6 is 9,070 MiB, at 8 13,449 MiB (2.9 GiB below the card).
**6 is the cap for a card of 12 GiB or more**: it leaves 7 GiB for a desktop or an emulator
beside the run. 8 was faster by a further fifth and passed, and stays open
(`GPU_VRAM_CAP=8` runs it).

**Since 2026-12-22 the cap follows what is free, not the card's size.** That day the desktop
held about 12.5 GiB of the 16, the probe still allowed 6, and two disc runs each went red on
one picture test that did not reproduce (cause suspected, not proven; a run at 3 was green).

Peak memory of one game on this card, from `/proc/<pid>/fdinfo` (`drm-memory-vram`, one row
per DRM client), a debug build of `7e4b066c36`, `--race --mode single_race --autopilot
--ticks 600`, load 21 to 38:

| game | size | peak MiB |
| --- | --- | ---: |
| Pulse PSP | 480x272 | 440 |
| Pulse PS2 | 1920x1080 | 438 |
| HD | 1920x1080 | 1,080 |
| 2048 | 1920x1080 | 1,349 |
| Omega | 1920x1080 | 3,155 |
| Omega, 4 views | 1280x720 and 1920x1080 | 3,177 and 3,174 |
| Omega | 3840x2160 | 3,412 (no test draws this) |

The same reading over 453 tests of the lead's disc slices (a sample every 0.1 s, one row per
test, its games summed): median 158 MiB, 8 tests over 1,536 MiB, 4 of them Omega at 2,724 to
3,158. The rule (`cap_for`):

    cap = 1 + (free - 3200) // 1536,  never below 1, never above 6 (4 under 11,776 MiB total)

One heavy game and ordinary ones beside it. `free` is the fullest dedicated card's: a test
takes the default adapter and the probe does not know which that is.

| 16,368 MiB card, used | free | cap |
| --- | ---: | ---: |
| up to 5,480 | 10,888 and more | 6 |
| 7,000 | 9,368 | 5 |
| 10,240 | 6,128 | 2 |
| 12,288 | 4,080 | 1 |

An empty 8 GiB card keeps 4 (3 once more than 368 MiB of it is taken). The two Omega
tests outside the four-slot modules that reach 3 GiB (`shield_shell_scroll`'s `omegas_`,
`split_screen`'s `omega_`) now hold two slots.

**What it does not cover.** The cap is read once per nextest run (each `lead-test-data` slice
reads it again), so memory another program takes during a slice is not seen. Under 3,200 MiB
free the cap is still 1 and an Omega test does not fit. Two Omega games can still overlap
beyond the one the rule reserves for, when both are in one test or in different slots. In-process
GPU tests are outside the group: on this card `oag_gpu::test_adapter` picks the discrete GPU,
and `oag-raceplay`'s unit tests (`tests::split_*`, `scene_blocks`, `portal_view`) hold about
420 MiB each, 6.6 GiB at once in the sampled moments, whatever the cap is.

How it is wired. nextest cannot make a group's size conditional and takes test groups only
at the top of the config, so `scripts/gpu_vram_cap.py` writes `target/nextest-gpu-vram.toml`,
a copy of `.config/nextest.toml` whose one `gpu-vram = { max-threads = N }` line is changed,
and hands it over with `--config-file`. nextest 0.9.154 runs a test that asks for more slots
than the group has (checked at a group of 1 with tests of 1, 2 and 4). `scripts/test-data.py`
(so `just test-data`, every `lead-test-data` slice) and `just test-data-affected` call it; CI
and `just test` run `cargo nextest` directly and keep 4. The probe reads, on Linux only:

- AMD cards: `/sys/class/drm/card*/device/mem_info_vram_total` and `_used` (an AMD reading
  under 2 GiB total is the integrated GPU's carve-out and is ignored);
- NVIDIA cards: `nvidia-smi --query-gpu=memory.total,memory.free` (10 s timeout);
- an Intel card at PCI `0000:00:02.0` (the processor's graphics) is ignored.

An unreadable or garbled value, a missing `nvidia-smi`, a discrete Intel card, another OS or a
machine with integrated graphics alone: 4. `GPU_VRAM_CAP=N` forces a cap (not an `OAG_` name,
which `test-data.py` hashes into its pass record). `just check-gpu-vram-cap` (in both gates)
runs the probe on made-up sysfs trees and a stand-in `nvidia-smi`: empty, half and full cards,
two cards, integrated only, unreadable and garbled readings, and every 64 MiB step of a 16 GiB
card for the fit. The 8 GiB notebook (`ssh nobby`) has not run it.

**The lead's full suite** (`just lead-test-data --full`, four slices, each under the gate lock,
the debug build prebuilt, both arms under the balanced profile (power-saver is the standing one; the pair is comparable with itself only), one run per arm, no `Out of Memory`
in either): the lock was held 252, 247, 254 and 223 s (976 s) with `GPU_VRAM_CAP=4`, and
186, 204, 228 and 184 s (802 s) with the probe's 6 (the card-size rule of that day), 18 % less. Load at the start of each arm
was 16 and 25; the other members' work moved it during both, so the saving is read as
roughly a sixth, not as a second count.

An Omega race load still asks for four slots; at 6 it leaves two, and the runs above
included those loads beside other games.

## Affected runs skip what already passed

Measured 2026-12-16 from `gate-times.tsv`, rows of 2026-12-15 and 16 (power profile
not logged; the workstation was on balanced on the 16th):

| who, recipe | runs | lock wait | hold |
| --- | ---: | ---: | ---: |
| member `test-data-affected` | 77 | 29,825 s | **49,129 s** |
| member `gate-affected` | 132 | 49,873 s | 21,646 s |
| lead `check` | 24 | 5,767 s | 4,396 s |

Two thirds of the held time was member disc runs, and 30 of 72 of those that ran
longer than a minute were a repeat in the same worktree (20,111 s, 9,505 s of it
straight after a red). `test-data-affected` called nextest directly, so a rerun paid
for everything again, and the lead's sliced runs, which did use the pass record, had
skipped nothing in any of their last ten runs: `data_inputs` hashed every directory
under `data/`, and a Deck build, a Ghidra build or an emulator save changed it.

Now `test-data-affected` runs `scripts/test-data.py affected`, and both share one
fingerprint (`scripts/test-data.py`, "The fingerprint"):

- **What an affected run records.** Per binary and fingerprint, the names that
  passed. A binary is skipped when every selected test is among them, or the whole
  binary passed in a `test-data` run. Anything but `PASS` in a binary drops both
  records for that fingerprint, so the next run runs all of its selected tests.
- **What no longer invalidates.** `gate-run.sh`'s own `OAG_GATE_*` variables (two
  are fresh temporary names, so through the gate no run could ever match the last
  one), `data/` directories nothing reads
  (`DATA_UNREAD`; the selftest fails when a crate or asset names one), nested
  `.git`, and the files at the top of `data/`. A run that follows another in the
  same worktree prints which shared inputs changed.
- **A stopped run no longer lends its fingerprints.** A sliced run is named by its
  binaries and flags, so a red or killed run's state was picked up by the next one,
  which recorded its passes under the old inputs. Slice 1 now starts over.
- **The mod submodules are hashed by content** (`checkout_inputs`): `git ls-files`
  lists each as one path, so neither a moved pointer nor a missing
  `submodule update` changed anything.
- **What now does, and did not.** The scripts a test names, with what they import
  (not all of `scripts/`: 23 of the last 60 merges touched it, 4 touched one of
  these), every crate `.rs`
  for the census that reads sources (`SOURCE_READERS`), the kernel release and the
  Vulkan libraries. The first two were stale-skip holes, unreached only because
  nothing was ever skipped.
- **What it still cannot see.** A driver that is not a `libvulkan*` file in
  `/usr/lib`, and anything a test reads outside the repository and `data/`. A flaky
  test that passed once on a binary is not run again on it. `OAG_TEST_DATA_FULL=1`
  runs everything selected.

Measured 2026-12-16, balanced profile, the shared lock, other lanes working:

| case | paid | skipped |
| --- | ---: | ---: |
| `just lead-test-data` on a tree it had just passed (load about 55), slices held | 297, 199, 212, 219 s | **5, 4, 5, 4 s**, 16,364 tests |
| `scripts/gate-run.sh test-data-affected` with a function appended to `oag-raceplay`, then twice more unchanged (load 40, 35, 27) | 565 s, 2,723 tests | **5 s, 5 s** |
| an ignored test that panics, added to `oag-bytes`, two affected runs | red | red again; `oag-disc` beside it skipped |

The lead row predates the `OAG_GATE_*`, script and submodule changes, which leave the
skip path as it was. Do not expect every rerun to be that short. Of the 30 repeats
above, 6 had no commit between them (3,869 s) and 5 changed only tests (3,576 s);
those are the expected win, in full or in part. The 17 that changed sources
(11,489 s) rerun every binary that links the change.

**The lead's gate now skips too**, so a flaky test in an unchanged binary is not met
again by a merge batch. `just lead-test-data --full` runs everything.

### A comparison picture reruns only its readers

`data/reference` (comparison pairs, notes) and `data/texture-packs` change during a
normal day, and each change used to move every binary's fingerprint. Both left the
shared inputs:

- **`reference/`** is fingerprinted by subdirectory, per test binary: a binary depends
  on the subdirectories named by the `.rs` files its `mod` lines reach (comments and
  `#[ignore]` reasons aside). A test file no root reaches, or one a `#[path]` or
  `include!` points at, counts for every binary of its package, as does `src/`.
- **`texture-packs/`** is fingerprinted whole, for a binary that names it or chooses a
  working directory (`current_dir`): the game's default mod search path lists
  `data/texture-packs` relative to it.

`REFERENCE_READERS`, `TEXTURE_PACK_CRATES` and `SPLIT_NAMED_IN_SRC` state what the
sources say, and the selftest fails on any difference: a new reader, a stale entry, a
name built from parts or left without its subdirectory, an asset or a reached script
naming either. What it cannot see is a path assembled from variables alone (the same
limit `DATA_UNREAD` has), so `--full` stays the answer to doubt.

Measured 2026-12-16 on the real listing of 128 test binaries, one file added in a
private copy of each directory (fingerprints only, so load does not enter). The
seconds are the summed `PASS` times of those binaries in the lead's four slice logs of
2026-12-13 (11,737 s over all; load not recorded):

| edit under | binaries rerun before | after | test seconds after |
| --- | ---: | ---: | ---: |
| `reference/compare-page`, `reference/decryption` | 128 | 0 | 0 |
| `reference/hd-craft-ibl-probe` | 128 | 1 (`oag-vex::it`) | 132 |
| `reference/hd-boot-chain` | 128 | 2 (`oag-game::it_h_l`, `oag-hd`) | 353 |
| `texture-packs` | 128 | 9 | 5,081 |

The first two are the ones that move daily; nothing under `texture-packs/` had changed
since 2026-12-14. The first run after this landed reruns everything once in each
worktree, as every fingerprint's composition changed.

## A red gate is found before it queues

`gate-affected` rows of 2026-12-15 and 16 that exited non-zero: 48 runs,
7,501 s held, 17,129 s waited. The failing recipe was recovered from the agent
transcripts (worktree, held seconds, exit code and time); four runs with no
transcript are classed by exit code (1 a script check, 101 cargo, 100 tests):

| failed | runs | held | waited |
| --- | --- | --- | --- |
| a check that compiles nothing (fmt, docs, the python and shell checks) | 23 | 4,089 s | 9,523 s |
| clippy and other cargo exit 101 | 13 | 2,094 s | 2,795 s |
| tests | 7 | 1,001 s | 3,431 s |
| `check-web` | 1 | 208 s | 473 s |
| interrupted | 4 | 109 s | 907 s |

The first row is 55 % of the red hold and all of it now ends before the queue, so
red holds are **projected** at 45 % of the above or less (clippy reds a prebuild
catches come on top). The margin under half is five points, and it is not yet
measured on new rows.

The prebuild had exited when the lock came in 56 of 119 runs that started one
(`done`, which includes one that had failed; 63 were stopped, red runs 26 of 40).

Cost: every `gate-affected` and `check` run now waits for `gate-early` before it
queues (18-42 s at load 30-57 on 24 threads, mostly `check-gate-run`,
`fmt-check` and `check-docs`), and the same checks run again under the lock,
beside the tests. Column 10 records it.

### `nice` does not cross terminals

Each agent's pane is a cgroup of its own (`tmux-spawn-*.scope`, `cpu.weight`
100), so `nice` and `chrt -i` rank a process only against its own pane. Measured
with a fixed all-core workload in one scope and two `gate-early` runs in two
others (load 24-63; seconds for the workload):

| early runs beside it | pairs | alone, mean | beside, mean |
| --- | --- | --- | --- |
| `nice -n 19` only | 9 | 11.4 | 14.6 |
| `CPUWeight=20` | 6 | 10.6 | 14.3 |
| `CPUWeight=idle` | 3 | 13.0 | 11.2 |

So while the lock is busy `gate-early` runs under
`systemd-run --user --scope -p CPUWeight=idle` (without it where there is no user
manager), and at normal priority when the lock is free. In the idle scope one run
of four took 120 s at load 51, the others 18 s or less; that delays only the
member's own entry into the queue. The idle result rests on three pairs.
`gate-prep` still relies on `chrt -i` and so does compete with a holder in
another pane.

`check-docs` took 94-102 s before this: `check-compare-environment.py`'s
stand-in `oag-game` looped forever on `--version` until a 30 s timeout, three
times. It now takes 2 s.

## A red check ends the run beside the tests

`[parallel]` starts every recipe of a gate at once, but `just` (1.60) lets them all run to
their end after one has failed and only then names it. Proven on a three-recipe stand-in
(2026-12-28): one fails after 1 s, the others take 3 and 6 s, and the run ends after 6 s.
In a gate that is the rest of the test run, spent on a tree already known to be red.

`gate-run.sh` hands `just` a shell of its own (`scripts/gate-shell.sh`), which notes a
failed recipe line; the locked half sees the note, stops the recipe's process group and
exits with that check's code. The last lines name the check and say that the tests were
cut short, so a short run is never read as a tested one. A red *test* recipe ends nothing
early, since the checks beside it finish in seconds. `OAG_GATE_KEEP_GOING=1` lets
everything finish.

## A gate outside the session that asked

A gate started by an agent is a child of its session: when a turn or a pane ends, the run
goes with it, minutes in, and leaves no verdict. `scripts/gate-queue.sh submit RECIPE` starts
`gate-run.sh` in a systemd user unit named after the worktree and returns; `wait` blocks
until the result and exits with its code, from any later shell; `status` lists the lanes;
`cancel` stops that lane's unit alone. The lock, its order and the exit code stay
`gate-run.sh`'s. The unit gets the caller's `PATH`, `KACHE_*`, `OAG_*` and cargo settings,
nice level and I/O class.

The result line carries the commit that was submitted, and `moved` when the tree is no
longer that one: such a verdict belongs to no commit.

## A drive's `until` is paced, its `ticks` is not

A drive script's `until` spends one tick of real time (16.7 ms) per waiting
frame, because the menus' worker threads answer on the wall clock; `ticks N`
runs unpaced, a few hundred microseconds a tick in a menu. So converting a
`ticks 30; expect K=V` to `until K=V` saves no run time (it can cost up to the
pace), and a `ticks N` in front of a long `until` on a race is a fast-forward,
not slack. Measured on a Pulse race (`target/quick/oag-game`, autopilot, load
38-55, three runs each): `until sim_tick=3000` took 57.4, 57.6, 60.4 s and
`ticks 6000` took 6 s. A wait whose keys the race settles by its own ticks
(`stage`, `sim_tick`, `race_seed`, `humans`, `count`, `endrace` until a screen is
up) is no longer paced while the simulation steps: 12.5, 10.3, 6.9 s for the same
3000 ticks. Conversions of waits on menu state are for a flake or a hidden
wall-clock dependency, not for time.

## Where the lock goes, and what a disc run costs in instructions

Rows of `gate-times.tsv` from 2026-12-16 to 2026-12-22 01:20 (balanced profile now, not
logged per row; 515 runs of the three recipes, 152,579 s held). The lead's slices are not in
the log: ten sets on 2026-12-21 and 22 held it for about 900 to 1,000 s each.

| what | held | share |
| --- | ---: | ---: |
| member `test-data-affected`, green (126 runs) | 75,713 s | 50 % |
| member `gate-affected`, green (184) | 33,971 s | 22 % |
| member `test-data-affected`, red (35) | 21,632 s | 14 % |
| lead `check`, green (67) | 12,419 s | 8 % |
| `gate-affected`, red (94, of which 50 never took the lock) | 7,774 s | 5 % |
| `check`, red (9) | 1,070 s | 1 % |

- **Member disc runs are 64 % of the held time.** The member rules leave the disc suite to
  the lead, yet 44 such runs held the lock for 30,703 s on 2026-12-21. Nothing in the tests
  buys as much as not running them.
- **The build under the lock** costs a disc run about 110 s when the lock was free and nothing
  was prebuilt (63 runs, mean 668 s, against 85 prebuilt ones, mean 558 s), some 6,900 s; a
  `gate-affected` 73 s (79 runs, 201 against 129 s), some 5,800 s. The runs differ in what they
  select, so both are estimates.
- **The red-gate projection was too good.** Red `gate-affected` holds were projected at 45 % of
  3,750 s a day or less ("A red gate is found before it queues"); 2026-12-17 and 21 read 2,237
  and 2,228 s, 60 %. Of those 66 red runs 44 ended before the lock.

A disc run's own cost, as user instructions per test (`perf stat -e instructions:u` in a nextest
target runner; the runner needs `target-runner = "within-wrapper"` on the wrapper scripts in
`.config/nextest.toml`, or nextest drops it). `just lead-test-data --full` before and after, under
the gate lock, load 25 to 91, all green:

| | before (`a384a73f8`) | after |
| --- | ---: | ---: |
| tests | 17,077 | 17,078 (one new unit test, none gone) |
| user instructions | 96,818 G | 89,033 G (-8.0 %) |
| without the four modules whose cost is cache state | 94,410 G | **87,451 G (-7.4 %)** |
| control, 15,304 tests that moved under 0.5 % | 43,049 G | 43,040 G |
| `gpu-vram` group, summed seconds (moves with load) | 3,572 s | 3,459 s |

The four modules are `net_hosted`, `net_rejoin`, `online_connect` (the first run in a worktree
builds `oag-server`, 490 G) and `vpk_deflated` (its first run writes a cached package, 320 G).
They were cold before and warm after, so their drop is not a saving.

| change | before | after |
| --- | ---: | ---: |
| `no_effects` on 164 test files whose tests read no cue, voice or sound line: a race load decoded every bank (half of an Omega load's samples were ATRAC9) | 20,050 G | 16,471 G |
| 2048's two shield tests hold the track screens (`graphics.advert_cards = off`): each frame at clock 1,000 s decoded the screen movie up to there | 1,098 G | 258 G |
| the 2048 menu walk boots once a process and walks copies: it booted, and baked the canvas pictures, about ninety times | 941 G | 140 G |
| whole GNF tiles copied a row at a time, `GXP\0` and `Shdr` tags found a block at a time (`omega_gnf`, `gcn`, the shader census, transparency and normal-map families; players' Omega and 2048 loads run it too) | 5,970 G | 5,514 G |
| the log file's filter read without a lock (`logging.md`): 10 % to 1 % of a photo-mode test's samples, mostly waiting, so few instructions (`drive`, `photo_mode`, `pause_menu`, `early_pipelines`) | 8,547 G | 8,435 G |

Each row is its own A/B against the before run, and later rows gain on tests of earlier ones too.
Nothing a test asserts changed: no race sound was read in those files (the simulation still
raises its cues, which some of them count), the walk prints the same 44 lines, and
the decoded GNF blocks are compared with the block-by-block walk.

What is left, by family after the change: `photo_mode` 3,338 G, `omega_wem` 2,848, `drive` 2,791,
`omega_gnf` 2,649, `pause_menu` 1,909, `ai_roll` 1,728, `movie` 1,685. The decoders and the
simulation are real work. `tests::pad_glow` loads each native circuit twice for two pad masks
(estimated 400 G, 0.5 %), if the pads could be re-armed on one load.

## Still open

- `lead-test-data` builds under slice 1's lock when `gate-run.sh check` was not
  run first in the same worktree (the `full` scope prebuilds the same debug
  workspace build); a lead who starts it cold pays the build there.
- `flock` does not queue in arrival order, so one gate can wait much longer than
  the rest (waits of 665 and 1,681 s for equal slices on 2026-11-23). The mean
  wait is unchanged by order; its spread is not.
- A `gate-run.sh` killed with `SIGKILL` leaves its idle-priority prebuild to
  finish on its own.

## A flake's text survives the next run

`scripts/test-data.py` writes `target/test-data.log` (or the slice's log) afresh on every run, so
a rerun erased the output of the test that had just failed. Every run now also writes a
timestamped copy, `target/test-data-logs/<log name>-<YYYYmmdd-HHMMSS>.log`, and keeps the newest
40 (`KEEP_LOGS`). Read a flake's failure block there before rerunning.
