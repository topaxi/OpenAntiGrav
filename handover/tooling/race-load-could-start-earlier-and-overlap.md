---
status: measure
titles: [pulse, pure, hd, 2048, omega]
updated: 2026-12-02
summary: "Race load: view-phase banks, pads and sim reads could split off the one race-load thread, and bytes could be read at circuit select; nothing measured"
size: M (30)
difficulty: hard (35)
---

# Race load: what could start earlier, and what could overlap

Question (maintainer): can the heavier load items start earlier, and run
without blocking each other? Answer in short: **partly**. The big items already
overlap (speed plans, race music, texture uploads, the scene build). What is
still serial is one `race-load` thread that reads the whole circuit in order,
with one `&mut Archives`. Splitting that thread is a real but modest win,
and starting the reads at circuit select is possible only with a cancel path and
a memory cap. Every figure below is from `load-time.md` or `frame-thread-cpu.md`,
not from a new run, unless the item says so.

Shares are **stale**: the phase table in [load-time.md](../../docs/architecture/load-time.md)
("Where the rest goes") was taken on 2026-10-07, headless (`--screenshot`), on the
development desktop, before the `flate2` inflate change and the pipeline-reach cut.
They are labelled "headless 2026-10-07" below. None of them is a Steam Deck
wall-clock share. The Deck is Zen 2, 4 cores and 8 threads (`load-time.md`, "On a
Steam Deck"), and its CHD split already uses all 8 threads.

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
   source pair, DLC packs (`148`-`170`); the circuit's own inputs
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
   render collision soup (`602`), **checkpoint then banks and announcers**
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

## What is already parallel, and what it cost to get there

- Speed plans on `race-load` beside the scene build: `frame-thread-cpu.md`,
  "The speed plans started on the race-load thread" (Outpost 7, 5.8 s to 4.3 s).
- The race music is fetched at LAUNCH: `race-music`, joined at the hand-off
  (`music-threads.md`, "A race's first track at launch"). Headless 2026-10-07 it
  was 14% of HD's main thread (not 14% of the player's wait, which overlaps).
- Texture upload during the load, through the sink (`race-load-transition.md`,
  "`race-load` uploads textures as it decodes them").
- The CHD split (up to 8 threads for a long read) and the read memo.
- The scene build off the frame thread, and its pipeline cache.

Not re-reported (open in [load-time-was-repeated-work-what-is-left.md](load-time-was-repeated-work-what-is-left.md)):
parallel decode of PVRTC and `.gxt` after serial reads, and block-parallel
inflate. Item P1 below relies on the same split, but for the banks and pads, not
the decodes.

## Earlier: worth a lane now

Ordered by expected win per unit of work. None is measured.

**E1. Read the circuit's bytes at circuit select.** `load_sim` (`sim.rs:134`-`390`)
reads the `.vex`, the handling and `<Global>` blocks, the weapon tables and the
DLC packs, none of which depends on the seed. Open the archives there, fill the
read memo (`memoising_reads`, `sim.rs:170`) and drop it if the choice changes.
The seeded steps stay at LAUNCH: the roster (`roster.rs:329`, `433`), the
family opponents (`sim.rs:376`) and the sim seed (`sim.rs:550`).
- Measured share: **unmeasured**. The sim phase is not split out in `load-time.md`.
- Estimated win: the sim-phase part of a race's wait, plausibly 0.1-0.5 s on
  the desktop (estimate; the read memo already turns most repeats into copies).
- Invalidated by: a changed track, source, DLC set, mods, team or class, mode,
  and by everything `plan_launch` refreshes (`load.rs:504`-`632`: language,
  HUD style, render profile, water, boost zoom, wingtip, quake, mods and
  extensions, seats, net, custom-track routing at `510`-`524`, the campaign
  skill at `485`). A speculative load must be keyed on those fields and
  rebuilt when one changes.
- Cancel: `stages::checkpoint` (`crates/raceplay/src/stages.rs:141`-`155`) and
  `stages::reader` (`163`-`172`) stop only on `gpu_workers::stopping()`, which is
  process exit and one-way. A per-load cancel flag is new. Dropping a
  `LoadWorker` detaches the thread (`worker.rs:30`-`34`), so a cancelled
  speculative load has to be stopped by that flag, not by the drop.
- Risk: determinism is safe if the seeded steps stay after LAUNCH, since the
  read bytes are the same whenever they are read. Simulation: the bytes feed
  it, the timing does not. Memory: the memo is 64 MiB (chosen), but a
  speculative `Loaded` kept while the menu runs is not, so do not keep the
  result, only the bytes.

**E2. Textures at circuit select (track model and its pads).** The biggest
serial read: the track model's textures (`view.rs:244`) and the pads
(`view.rs:306`) are 28% (2048) and 14% plus 17% (HD) of their loads (headless
2026-10-07). Doing them at select means the sink uploads while the menu is
resident.
- Measured share: headless 2026-10-07 (see the table above).
- Estimated win: up to the same share, cut only by how long the player spends
  on the picker (estimate).
- Risk: **memory and VRAM.** Omega is about 1 GiB RSS and Tech De Ra holds
  1.4 GiB of textures (`load-time.md`, item 4), against an 8 GiB GPU that the
  `gpu-vram` group already caps. A speculative upload that is then thrown away
  doubles that. Keep decodes on the host and upload only at LAUNCH, or cap it.
  Not recommended before E1 and P1-P2 are measured.

**E3. Race music at circuit select.** The track is picked from the run's state
(`RacePick`, `music-threads.md`), so it could start at select. But it already
overlaps the load (step 2), so it wins only where the music decode is longer
than the load, which is Omega's ATRAC9 path ("ATRAC9 music decode on ten threads",
`load-time.md`) and the PS2 WAD read.
- Measured share: unmeasured on the player's path.
- Estimated win: 0 where the load is longer, else the difference (estimate).
- Measure first with the dwell method below; likely a negative result.

## Parallel: worth a lane now

Ordered by expected win per unit of work. Each splits one `&mut Archives`
chain, so each needs its own `Archives` handle on its own thread. The manifest
is shared by the parsed-archive cache (`psarc/parsed.rs`, 128 entries), so a
second handle costs the decode of its own blocks, not a second parse.

**P1. Audio banks and announcers off `view.rs`** (`view.rs:714`,
`load/audio.rs:11`-`50`). They read the sound banks chosen by the title, the
mode and `vr_fx` (`sfx::circuit_manifest`, `712`), none of which needs a texture
or the track model. Start them on a thread at the top of `load_view`, or
earlier in `load_sim` once `mode` and `track` are known.
- Share: **headless 2026-10-07, HD 6%**; 2048 and Omega not given (unmeasured).
- Estimated win: up to that share of the serial load (estimate: about 0.1 s on
  the desktop for HD, more on the Deck).
- Simulation: no. The view phase only; cues are per-tick output (ADR-0018).
- Ordering: `Seams` marks and the report lines keep their order because they
  are written where the step runs, not where it finishes. Check the load report
  line for line (`load-time.md`, "Proof that nothing changed").
- Measure: `cargo build --release -p oag-game`, then
  `./target/release/oag-game data/images/hdfury-ps3-eu-dec.iso --no-audio --measure-race-load 2`
  (Deck: `--measure-race-load 2` after `just deploy deck`). Read the spans for
  the view phase. Expected: the view phase shortens by the banks' share.

**P2. Pads beside the track model** (`view.rs:306`, `pads.rs:17`-`43`). The pad
models read the geometry bytes (`view.rs:227`) and their own textures through
`crate::stages::reader(archives)`. Run them on a thread with their own handle,
started once the geometry is read, and join before `Loaded` (`1041`).
- Share: **headless 2026-10-07, HD 17%** (pads). The split between their reads and
  their decodes is unmeasured; if most of it is decode, P2 is a decode split and
  overlaps the open item in the "not re-reported" list.
- Estimated win: up to the pads' share, shared with the track model on the same
  core budget (estimate: 0.2-0.3 s on HD's desktop path).
- Simulation: the pad *models* are drawn; the speed pads' placement is `setup`
  (sim input, read only). Not a simulation change.
- Risk: two threads inside the texture sink. The upload order must stay the same
  for the report line `reused` counts (`load-time.md`, item 4); decode order
  does not change pixels.

**P3. Sim reads beside the track inputs** (`sim.rs:212` against `223`-`342`).
Most of the team, hull, handling, `<Global>` and weapon reads do not need the
track's own inputs (`variant::circuit_hull`, `sim.rs:227`, does). Read them on
a second handle while the track resolves.
- Share: unmeasured (the sim phase is not split out).
- Estimated win: small (estimate: a few tens of ms, since these reads are small
  next to the track's inflate).
- Simulation: yes, the sim reads feed `SimSetup`. Splitting the reads changes
  no value, but every read must still land in the same field. A test that
  compares the `SimSetup` bytes before and after is the guard.
- Lower than P1 and P2; take it only with a measured sim-phase share.

**P4. Render collision soup off the view thread** (`view.rs:602`,
`render_collision::build_model`, gated on `options.collision`). It is a pure
function of the track's collision data, so it can run on a worker started with
`collision_world`. Load-time.md lists "collision raycasts" inside 2048's track
model (28%); whether that is this soup or the sim collision is unmeasured.
- Share: unmeasured; it is off unless `--collision` is on.
- Simulation: it draws; the sim collision world (`track_inputs.rs:192`) is the
  one the simulation reads, and is not moved.

**P5. The race build beside the circuit load.** Not a parallel item for the
player's path today, because `advance_race_build` waits for `is_finished`
(`load.rs:845`). Splitting it would start the crafts and weapon pools off the
circuit's own data. The constraint is the pipeline cache: `BuildCacheScope` is
thread-local (`race-load-transition.md`, "The shader module and pipeline
cache"), so a second thread builds its own pipelines, and `race-build` already
pays 0.2-0.4 s. Put it last until P1-P2 are measured.

## Risks, for any of the above

- **Determinism.** Nothing the simulation reads may depend on thread timing.
  Today the sim-side values come from `race-load`'s fixed order and from the
  seed drawn at LAUNCH (`roster.rs:329`). Keep every seeded step after LAUNCH,
  and collect each thread's result by name, never by which one finishes first.
  Collision (`track_inputs.rs:192`) is a simulation input: moving it to another
  thread is allowed only if the bytes and the order of the colliders do not
  change. The `determinism` CI job catches a changed hash, not a new `HashMap`
  iteration that feeds `SimSetup`, so review the new code for that.
  `oag-disc` and `oag-assets` are outside the determinism set; `oag-raceplay`'s
  sim half is inside what it hands to `oag-race` and `oag-gameplay`.
- **Memory peak.** Headless peaks: HD 678-733 MiB, Omega 988-1,032 MiB, 2048
  339-382 MiB (`load-time.md`, "Race load"). Each extra handle keeps its own
  decode buffers and read memo (64 MiB in all, chosen). P2 and E2 raise the
  peak; measure `/usr/bin/time -f %M` before and after.
- **Cancellation.** Only E1 and E2 need it. A flag checked in
  `stages::checkpoint` and `stages::reader`, set by `LoadWorker`'s drop, is the
  hook. Without it a speculative load runs to its end and holds GPU memory.
- **Deck.** 8 threads, all used by the CHD split on a big read. A second
  handle on a second thread contends with it. A desktop win may vanish there;
  measure on the Deck (`--measure-race-load 2` after `just deploy deck`, from
  a Desktop Mode terminal).
- **Measurement.** `--measure-race-load` presses LAUNCH on the first menu frame
  (`race-load-transition.md`, "Measuring it"). It has no dwell, so it cannot
  show an earlier-start win (E1-E3 would read as zero). Use the `--drive`
  method below for E1-E3. P1-P4 can use `--measure-race-load`.

## Measuring

**Parallel items (P1-P4).** The existing probe:

```sh
cargo build --release -p oag-game
./target/release/oag-game data/images/hdfury-ps3-eu-dec.iso --no-audio --measure-race-load 2
```

Quote the table's "confirm to first race frame" and the `race-build` spans, and
the worst loading frame. Expected: the view phase shorter by the moved step's
share, and the report's lines identical
(`RUST_LOG=oag_raceplay=debug,oag_game=debug`, diffed before and after).

**Earlier items (E1-E3).** The probe needs a dwell on the picker. A `--drive` script
can give one (`ticks N` is in `docs/tools/oag-game.md`'s table). Sketch, from the
example at `docs/tools/oag-game.md:194`-`199`, with a dwell of 5 s (`ticks 300`)
on the confirm screen:

```sh
./target/release/oag-game data/images/pulse-psp-eu.chd --no-audio --no-intro --seed 7 \
  --drive 'boot; select racebox; press cross; until page=race; select launch_race; press cross; until screen=picker; select 16_Track; press cross; until screen.id=ship-select; select Feisar; press cross; ticks 300; press cross; until stage=race within 3000'
```

Read `race load reached ... after N ms` (`stages.rs:104`) and `race hand-off:
... since the scene was ready` (`session/load.rs:996`) at debug level. With a
dwell longer than the load, a start at select shows the load's stages before the
confirm, and the confirm-to-hand-off interval drops to the scene build alone.
Run it with `XDG_CONFIG_HOME`, `XDG_DATA_HOME` and `XDG_STATE_HOME` under a
scratch profile, and set `unlock_everything = false` if the track or ship is locked.
`load-trace`'s stage log (in flight on its own branch) gives per-step spans; use
it once merged. The drive's script names a track and ship: check the names
against the disc first (`16_Track` is Talon's Junction on Pulse PSP, per
`frame-thread-cpu.md`; `Feisar` is the ship used there).

## Open

- **No share is measured on the player's path.** Every phase share above is the
  2026-10-07 headless figure, before later cuts. The first step is to re-take
  them with `load-trace`'s stage spans on Pulse PSP, Pulse PS2, HD Fury and
  2048.
- **E1-E3 are unmeasured.** The dwell script above has not been run.
- **P1-P4 are unmeasured on the Deck**, the machine where the load matters most
  (`load-time.md`: HD 15.2 s to 3.5 s there).
- **A cancel flag does not exist.** E1 and E2 need one (see Risks).
- **The shared pipeline cache** blocks P5 and any pipeline built off the frame
  thread (`race-load-transition.md`, "The shader module and pipeline cache").

## Next Steps

1. Run `--measure-race-load 2` on Pulse PSP and HD Fury, record the view-phase
   spans, and write the re-taken shares into `load-time.md`. About 20 minutes.
2. Prototype P1 (banks on their own handle): one function, one extra
   `Archives`, the report diffed. About an hour if the handle opens cheaply;
   half a day if it does not.
3. Run the dwell script above on Pulse PSP once before and once after any
   E-item. Estimate: 30 minutes to write, a few minutes per run.
4. Decide E2 only after P1-P2 show whether a second handle pays on the Deck.
