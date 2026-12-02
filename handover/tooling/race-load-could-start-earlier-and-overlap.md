---
status: measure
titles: [pulse, pure, hd, 2048, omega]
updated: 2026-12-02
summary: "Race load: banks and HD pads beside the track model; circuit bytes read on Ship Select (PSP -13 %, HD 0); decode, effects, livery open"
size: M (30)
difficulty: hard (35)
---

# Race load: what could start earlier, and what could overlap

Question (maintainer): can the heavier load items start earlier, and run
without blocking each other? Answer in short: **partly**. The big items already
overlap (speed plans, race music, texture uploads, the scene build). What is
still serial is one `race-load` thread that reads the whole circuit in order,
with one `&mut Archives`. Splitting that thread is a real but modest win, and
starting reads at circuit select needs a cancel path and a memory cap. Every
figure below comes from `load-time.md` or `frame-thread-cpu.md`, not from a new
run, unless the item says so.

Shares are **stale**: the phase table in [load-time.md](../../docs/architecture/load-time.md)
("Where the rest goes") was taken on 2026-10-07, headless (`--screenshot`), on the
development desktop, before the `flate2` inflate change and the pipeline-reach cut.
They are labelled "headless 2026-10-07" below. None is a Steam Deck wall-clock
share. The Deck is Zen 2, 4 cores and 8 threads (`load-time.md`, "On a Steam
Deck"), and its CHD split already uses all 8 threads.

## The graph today

Thread names are those of [race-load-transition.md](../../docs/architecture/race-load-transition.md)
(its table "The rule"). Line numbers are from `main` at fbc7005f3.

**Frame thread, at LAUNCH RACE**

1. `plan_launch` (`crates/game/src/app/session/load.rs:463`): draws the seed
   (`481`, `race_seed::for_launch`), refreshes settings, mods, seats and net
   (`504`-`625`), and decides `plan_ahead` (`630`: no net, no split seating, no
   humans seat change).
2. `start_race_loading` (`647`): the texture sink (`687`); `race-load` spawned
   (`LoadWorker::spawn`, `crates/raceplay/src/worker.rs:85`); `race-music` spawned
   (`race_music_fetch`, `load.rs:716`). Both run in parallel from here.

**`race-load` thread** (`worker.rs:141`), strictly in order, one `&mut Archives`:

3. `load_sim` (`crates/raceplay/src/load/sim.rs:97`, body `134`-`390`): open the
   source pair and DLC packs (`148`-`170`); the circuit's own inputs
   (`track_inputs::resolve`, `212`: `.vex` nodes, `collision_world` at
   `track_inputs.rs:192`, start, pads); the team and hull files (`223`-`235`);
   handling, `<Global>`, zone and skill (`235`-`311`); weapons, weapon AI,
   detonator and score law (`333`-`342`); the roster (`364`, `371`, `376`).
   The roster reads `options.roster_seed()` (`roster.rs:329`, `433`), so it is
   seeded from the launch. The sim seed is `sim.rs:550`.
4. `load_view` (`crates/raceplay/src/load/view.rs:18`): every model and texture.
   Order that matters: `ps3_geometry` (`227`), the track model with its
   textures (`244`), sky (`415`), circuit pads (`453`, `493`, `532`), the
   staging and probes (`350`-`375`), `gantry_visibility::build` (`575`), the
   render collision soup (`602`), **checkpoint, then banks and announcers**
   (`711`-`714`, `audio.rs:11`), rumble (`725`), the HUD (`806`), the intro,
   now-playing and panel reads (`858`-`889`), `Loaded` (`1041`).
   The pads are `ps3_pad_models` (`view.rs:306`, `pads.rs:17`): they read the
   same geometry bytes, after the track model.
5. Natively, the same thread then starts the race and begins the speed plans
   (`worker.rs:159`-`180`, only `plan_ahead && forked`). Done, see below.

**`race-build` thread** (`crates/game/src/app/race_build.rs`, `BuildWorker::spawn`):

6. Starts only when `race-load` has *finished*: `advance_race_build`
   (`load.rs:790`) returns while `!worker.is_finished()` (`845`), then spawns the
   build with a `Request` (`863`-`887`). The scene build, mesh by mesh
   (`Scene::new` opens `pipeline_cache`'s scope), then `warm_up`. Measured after
   the pipeline cache: 195-372 ms build, 3-6 ms warm-up, desktop, Pulse and HD
   (`race-load-transition.md`, "Measurements"). The Deck is unmeasured.

**Frame thread, the hand-off**

7. `arrange_race` (`load.rs:820`, `session/arrange.rs:12`), and
   `begin_speed_plans` (`arrange.rs:188`, which keeps the job from step 5 when it
   still fits).
8. `finish_race_loading` (`load.rs:921`) waits for the speed plans
   (`speed_plans_ready`, `944`) and the fade. `race_on_screen` (`1011`) joins
   the music fetch (`1039`), which has been running since step 2.

On the native build the frame thread's `take()` writes no uploads: the
parked-upload budget (`race_build.rs:87`-`88`) is `wasm32` only.

## What is already parallel

- Speed plans on `race-load` beside the scene build: `frame-thread-cpu.md`,
  "The speed plans started on the race-load thread" (Outpost 7, 5.8 s to 4.3 s).
- The race music is fetched at LAUNCH: `race-music`, joined at the hand-off
  (`music-threads.md`, "A race's first track at launch"). Headless 2026-10-07 it
  was 14% of HD's main thread, which overlaps the load on the player's path.
- Texture upload during the load, through the sink (`race-load-transition.md`,
  "`race-load` uploads textures as it decodes them").
- The CHD split (up to 8 threads for a long read) and the read memo.
- The scene build off the frame thread, and its pipeline cache.

Not re-reported (open in [load-time-was-repeated-work-what-is-left.md](load-time-was-repeated-work-what-is-left.md)):
parallel decode of PVRTC and `.gxt` after serial reads, and block-parallel
inflate.

## Worth a lane now

Ordered by expected win per unit of work. None is measured.

**E1. Read the circuit's bytes before LAUNCH: landed for the circuit's own entries** (`oag_raceplay::Prefetch`,
[load-time.md](../../docs/architecture/load-time.md) "Tenth round"). Track Select's confirm starts a
`race-prefetch` thread on a disc image of its own that reads the circuit's `.vex`, a 2048 circuit's
collision container, HD's probes and sky into a `ReadAhead` store; the launch hands it to the load, whose
`Archives` takes them instead of reading the disc. A flag stops the reader when the load starts and when the
player backs out or picks again; a taken entry is checked against the archive that holds it, so a stale
one is a miss. Measured with a 2 s dwell: **Pulse PSP confirm to first frame 931 to 808 ms (-13 %)**, HD
1,827 to 1,818 ms (inside the spread), Omega no change, peak RSS +3 % PSP, +1.6 % HD, 0 % Omega.

- **Decided, the byte cache**: a store of its own (`oag_assets::read_ahead`, 32 MiB per entry, 48 MiB in
  all), not a raised memo cap; a taken entry over the memo's 1 MiB cap is held apart up to 8 MiB for the
  load's repeat reads and reported as a disc read would be.
- **The model container beside the track file** (HD 19 MiB, Omega 31 MiB) is read by the prefetch since
  the process pins glibc's mmap threshold (`docs/architecture/memory.md`, "The mmap threshold"); without
  the pin it raised Omega's peak RSS by 300 MiB. The ship-select group (team, hull, handling, weapons) is under 3 ms on PSP and HD.
- **The ship's reads were measured and not prefetched** ([load-time.md](../../docs/architecture/load-time.md), "The ship's reads: a negative result"): Ship Select's open already lands, a step is one frame, the preview and the race read different entries, and the ceiling is about 22 ms of an HD load (8 ms of PSP's) because the rest of `livery and grid` is RCS and GTF decode. Only a decoded-asset prefetch reaches it.
- **Not measured**: the Deck, Pulse PS2, Pure, 2048 (same code, not timed).

**P1. Audio banks and announcers on their own thread**: landed, see
[load-time.md](../../docs/architecture/load-time.md) "Seventh round". HD Vineta K confirm to first frame
2,428 to 2,088 ms with the banks alone, Pulse PSP `16_Track` 790 to 746 ms.

**P2. Pads beside the track model**: landed with P1 (HD only; Pulse PSP has no pad models).
HD 2,088 to 1,832 ms. The pad thread decodes the track model's textures a second time (57 MiB
re-read, its own memo), 510 ms against 347 ms for the model build, so 163 ms of the wait is
still on the path: a read memo the two handles share, or the pads' textures taken from the
model's decode, is the follow-up (measure: the `pad models: wait` row of the stage table, HD).

**P6. `effects library` and `livery and grid` beside the track model** (HD 188 ms and 135 ms
on the `race-load` thread, 14 ms and 12 ms on PSP). Neither was split out here; both read
through `craft_of(&mut craft, &mut archives)`, so the craft handle comes along. Measure the
same way (the table's `race-load landed` row, HD menu path). A third load thread on the Steam
Deck (4 cores, 8 threads) is the cost; measure there first.

## Later

**E2. Textures at circuit select (track model and its pads).** The biggest
serial read: the track model's textures (`view.rs:244`) and the pads
(`view.rs:306`) are 28% (2048) and 14% plus 17% (HD) of their loads (headless
2026-10-07). Doing them at select means the sink uploads while the menu is
resident.
- Measured share: headless 2026-10-07 (see above).
- Estimated win: up to the same share, cut by how long the player spends on the
  picker (estimate).
- Risk: **memory and VRAM.** Omega is about 1 GiB RSS and Tech De Ra holds 1.4 GiB
  of textures (`load-time.md`, item 4), against an 8 GiB GPU that the `gpu-vram`
  group already caps. A speculative upload that is then thrown away doubles that.
  Keep decodes on the host and upload at LAUNCH, or cap it. Wait for E1, P1 and
  P2 to be measured.

**E3. Race music at circuit select.** The track is picked from the run's state
(`RacePick`, `music-threads.md`), so it could start at select. But it already
overlaps the load (step 2), so it wins only where the music decode is longer
than the load: Omega's ATRAC9 path ("ATRAC9 music decode on ten threads",
`load-time.md`) and the PS2 WAD read.
- Measured share: unmeasured on the player's path.
- Estimated win: 0 where the load is longer, else the difference (estimate).
- Likely a negative result. Measure with the dwell method below before building.

**P3. Sim reads beside the track inputs** (`sim.rs:212` against `223`-`342`).
Most of the team, hull, handling, `<Global>` and weapon reads do not need the
track's own inputs (`variant::circuit_hull`, `sim.rs:227`, does). E1 already moves
them to ship select; P3 is the same split within one screen's load.
- Share: unmeasured (the sim phase is not split out).
- Estimated win: small (estimate: a few tens of ms, since these reads are small
  next to the track's inflate).
- Simulation: yes, the reads feed `SimSetup`. Each read must land in the same
  field. The guard is a `SimSetup` comparison before and after (a state hash of
  the setup, if one exists, or a `Debug` dump in a scratch test).
- Take it only with a measured sim-phase share.

**P4. Render collision soup off the view thread** (`view.rs:602`,
`render_collision::build_model`). It is gated on `options.collision`, which is set
only by the debug CLI flag `race_debug.collision` (`crates/game/src/app/cli/race_debug.rs:95`,
`prepare.rs:272`). A player never sees it, so the win is zero for players. It is
listed for debug builds only. The simulation's own collision world
(`track_inputs.rs:192`) is what the sim reads and is not moved.

**P5. The race build beside the circuit load.** Not a parallel item for the
player's path today, because `advance_race_build` waits for `is_finished`
(`load.rs:845`). Splitting it would start the crafts and weapon pools off the
circuit's own data. The constraint is the pipeline cache: `BuildCacheScope` is
thread-local (`race-load-transition.md`, "The shader module and pipeline cache"),
so a second thread builds its own pipelines, and `race-build` already pays
0.2-0.4 s. Last, until P1-P2 are measured.

## Risks, for any of the above

- **Determinism.** Nothing the simulation reads may depend on thread timing.
  Today the sim-side values come from `race-load`'s fixed order and from the seed
  drawn at LAUNCH (`roster.rs:329`). Keep every seeded step after LAUNCH, and
  collect each thread's result by name, never by which one finishes first.
  Collision (`track_inputs.rs:192`) is a simulation input: moving it to another
  thread is allowed only if the bytes and the order of the colliders do not
  change. `oag-raceplay` is outside the `check-determinism` scan, but `SimSetup`
  feeds the hashed simulation, so the guard for P3 and E1 is a `SimSetup`
  comparison before and after, not the lint. The `determinism` CI job catches a
  changed hash, not a new `HashMap` iteration that feeds `SimSetup`, so review
  the new code for that.
- **Memory peak.** Headless peaks: HD 678-733 MiB, Omega 988-1,032 MiB, 2048
  339-382 MiB (`load-time.md`, "Race load"). Each extra handle keeps its own
  decode buffers and read memo (64 MiB in all, chosen). P2 and E1 raise the peak;
  measure `/usr/bin/time -f %M` before and after.
- **Cancellation.** E1 and E2 need it. A flag checked in `stages::checkpoint` and
  `stages::reader`, set by the `LoadWorker`'s drop, is the hook. Without it a
  speculative read runs to its end and holds memory.
- **Deck.** 8 threads, all used by the CHD split on a big read. A second handle on
  a second thread contends with it. A desktop win may vanish there; measure on the
  Deck (`--measure-race-load 2` after `just deploy deck`, from a Desktop Mode
  terminal).
- **Measurement.** `--measure-race-load` presses LAUNCH on the first menu frame
  (`race-load-transition.md`, "Measuring it"). It has no dwell, so it cannot show
  an earlier-start win. E1, E2 and E3 would read as zero there. P1 and P2 can use it.

## Measuring

**Parallel items (P1, P2).** The existing probe:

```sh
cargo build --release -p oag-game
./target/release/oag-game data/images/hdfury-ps3-eu-dec.iso --no-audio --measure-race-load 2
```

Quote the table's "confirm to first race frame", the `race-build` spans and the
worst loading frame. Expected: the view phase shorter by the moved step's share,
and the report's lines identical (`RUST_LOG=oag_raceplay=debug,oag_game=debug`,
diffed before and after).

**Earlier items (E1, E3).** Confirm-to-first-frame exists under
`--measure-race-load`, through the `load_probe` recorder (`session::load_probe`,
`perf::transition::Recorder`), and under `--drive` as the `race load: confirm to first race frame` debug
line (a drive draws only what it is asked to: end the walk with `draw`). The debug
lines are not enough: `race load reached ... after N ms` (`stages.rs:104`) counts
from the worker's scope open, which is the press today and the select under E1; and
`race hand-off: ... since the scene was ready` (`session/load.rs:996`) counts from
scene-ready. So the first step of any E lane is one of: run the recorder under
`--drive`, or add a timestamped line at `launch_race` (`session/load.rs:430`).

The drive walk itself can dwell, since `ticks N` is in `docs/tools/oag-game.md`'s
table. A sketch, from the example at `docs/tools/oag-game.md:194`-`199`, with a
5 s dwell (`ticks 300`) after ship select and before the press that starts the
load:

```sh
./target/release/oag-game data/images/pulse-psp-eu.chd --no-audio --no-intro --seed 7 \
  --drive 'boot; select racebox; press cross; until page=race; select launch_race; press cross; until screen=picker; select 16_Track; press cross; until screen.id=ship-select; select Feisar; ticks 300; press cross; until stage=race within 3000'
```

Run it with `XDG_CONFIG_HOME`, `XDG_DATA_HOME` and `XDG_STATE_HOME` under a scratch
profile, and set `unlock_everything = false` if the track or ship is locked. Check
the names against the disc first: `16_Track` is Talon's Junction on Pulse PSP
(`frame-thread-cpu.md`), and `Feisar` is the ship that doc uses. Until E1 exists,
the dwell only shows the baseline; the win appears once a speculative read runs
during it. `load-trace`'s stage log (in flight on its own branch) gives per-step
spans; use it once merged.

## Open

- **Shares re-taken for HD Fury and Pulse PSP only** (load-time.md "Seventh round").
  Pulse PS2, Pure, 2048 and Omega still carry the 2026-10-07 figures; re-take them with
  `--race --screenshot` and the stage log (`RUST_LOG=warn,oag=debug`).
- **E3 is unmeasured.** E1 is measured under `--drive` with `wait N` (a wall-clock dwell; `ticks` are
  unpaced) and the `race load: confirm to first race frame` debug line.
- **P1-P2 are unmeasured on the Deck**, the machine where the load matters most
  (`load-time.md`: HD 15.2 s to 3.5 s there). They add two threads beside `race-music` and
  the scene build; the desktop win may shrink on 4 cores.
- **Omega's peak RSS is +116 MiB** (1,348 to 1,464 MiB headless) with the banks beside the
  track model's decode; no pad thread there. A lane that wants it back could read Omega's banks
  after the model decode (serial) or cap the thread by the title's `Wwise` size.
- **E1 has its stop flag** (`ReadAhead::stop`, checked between the prefetch's reads); the banks and
  pads threads still end on their own (the pads' reader checks `gpu_workers::stopping`, the banks run
  to their end, tens of ms), and E2 would need a flag in the sink's decode.
- **The shared pipeline cache** blocks P5 and any pipeline built off the frame
  thread (`race-load-transition.md`, "The shader module and pipeline cache").

## Next Steps

1. Measure P1/P2 on the Steam Deck (`just deploy deck`, then `--measure-race-load 2`
   or the `--drive` walk; 1080p and 4K per the standing rule). About an hour.
2. Share one read memo between the two handles, or take the pads' textures from the model's
   decode (P2's 163 ms wait). About half a day; byte-identical pixels is the check.
3. ~~Make confirm-to-first-frame visible under `--drive`~~ done: `wait N` and the
   `race load: confirm to first race frame` line.
4. Decide E2 only after the Deck shows whether a second handle pays there. HD's cost is decode, not
   the disc (the prefetch moved its `race-load` 1,092 to 1,068 ms), so E2 is where an HD dwell would pay.
5. ~~Fix the process's mmap threshold and re-offer the model container to the prefetch~~ done
   (`heap::pin_mmap_threshold`, `docs/architecture/memory.md`, "The mmap threshold").
