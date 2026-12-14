---
status: re-first
titles: [all]
updated: 2026-12-14
summary: "Ratchet, runtime counter and Prepared<T> landed; frame reads confirmed at runtime (F1, F14, language, hosted_map) wait to move off the frame."
size: M (50)
difficulty: medium (60)
---

# Frame-thread prep is hand-rolled per screen

Question (drive lead, 2026-12-13): every stall fix so far hand-rolled the same scaffolding around
`oag_thread::Task`. Is there one shared shape worth a mechanism, and can a ratchet stop new
frame-thread disc reads?

**Answer in short.** Yes to both, with a caveat. Only about a third of the sites are "prepare,
then take on a later frame" (shape A). The rest are detached writes, joins the load owns, or
network state machines, and they should not share that interface. A ratchet can count disc and
archive calls outside worker closures and freeze the count per file. It cannot prove reachability
from the frame loop, so it needs a runtime counter next to it.

Method: `rg` over `crates/game`, `crates/raceplay`, `crates/sound`, `crates/audio` and `crates/mesh`
for `Task::spawn`, `thread::spawn`, `on_big_stack`, `par_map` and the archive and file-read calls,
then the enclosing function and its caller for each. Line numbers are from `main` at 27979deed
unless marked as the branch `2048-endrace-hitch`. **No build, no run, no measurement was made for
this page.** Frequencies are read from call sites.

Existing coverage, not re-reported: `handover/tooling/render-thread-io-after-the-finish-frame-fix.md`
(item 3, "the sweep", is this page's remit; items 2 and 4 are related) and
`docs/rendering/frame-thread-cpu.md` ("The finish frame", "The remaining menu reads off the frame
thread", "A picker's opening read"). The source-scan tests this page would retire are
`crates/game/src/app/session/endrace/prefetch.rs:301`
(`the_finishing_frame_reads_no_disc_and_builds_no_gpu_resource`) and
`crates/game/src/app/race_stage/endrace/modes_tests.rs:233-261`.

## 1. Inventory: production spawn sites

Count: **41 `Task::spawn` sites** (25 game, 8 raceplay, 6 sound, 2 audio), plus **1 synchronous
`on_big_stack`** (row 6, a join at once, not a `Task`), plus **4 `par_map` call sites**. No production
`std::thread::spawn` exists in these crates; the only ones are in tests.

Excluded, with reason: `crates/raceplay/src/stages.rs:196` (test), `crates/mesh/src/mesh/rcs/shared_pictures.rs:129`
(test), `crates/game/src/custom_tracks/tests.rs:77` (test), and `crates/game/src/app/web.rs:285,310,324,328`
(`fault-test`, web fault hooks, test entry points).

Columns: site, name, what it prepares, who takes it and when, fallback, test. "not read" means the
consumer was not traced; it is not a claim that none exists. Shape letters are in section 3.

### game

| # | Site | Task name | Prepares | Consumer, when | Fallback | Test | Shape |
|---|---|---|---|---|---|---|---|
| 1 | `crates/game/src/records.rs:1304` `save_in_background_to` | `records-save` | record, ghost and loyalty writes | none; detached, a lock serialises writers | none | none in file | B |
| 2 | `crates/game/src/team_hull.rs:225` `start` (native) | `team-hull` | 2048 Select Team hull: archive read, model, GPU build | `poll` `:268` lands it on a later frame via `land` `:252`; `wait` `:277` only from capture (`capture.rs:1455`) | screen draws no hull; `failed` list, warn | `:329`, `:347` (layout only) | A |
| 3 | `crates/game/src/hud_overlay.rs:532` `retarget` | `hud-vector-icons` | SVG icon placement | `vector.pending` polled; not traced further | not read | 2 in file, not read | A |
| 4 | `crates/game/src/app.rs:305` `launch` | `licences` | parse the licence document | detached warm | none | none | B |
| 5 | `crates/game/src/clip.rs:74` `Player::spawn` | label, e.g. `ship unlock movie` | movie open and first frame decode | `unlock_movie.rs:46` pumps the player per frame | error, no movie | none | A |
| 6 | `crates/game/src/app/stage.rs:499` `on_big_stack("race-stage")` | `race-stage` (not a `Task`) | race stage build | the caller joins at once (`:499-500`); the frame is blocked for the build, on the loading path | error propagates | none | C |
| 7 | `crates/game/src/app/launcher_stage.rs:112` | `steam-shortcut` | Steam shortcut write | task held and polled; report logged | `Report::Failed` logged | none | A |
| 8 | `crates/game/src/app/launcher_stage.rs:170` `poll_index` | `vpk-index` | VPK index of disc sources | polled per frame in `poll_index` | cancel flag | none | A |
| 9 | `crates/game/src/app/launcher_stage.rs:210` | `launcher-art` | art of the launcher's sources (disc) | `self.art` polled | not read | none | A |
| 10 | `crates/game/src/app/picker_stage/read.rs:255` `Pending::start` | `preview-read` | ship and track selection read (archives, preview build) | `picker_stage.rs:379` `finished_within(OPENING_WAIT = 8 ms)` (`:35`), else stays pending | stays pending; `join` `None` on failure | none in file | A |
| 11 | `crates/game/src/app/web/prepare.rs:61` | `vpk-index` (web) | VPK index, web build | prepare step before the first frame | not read | not read | A |
| 12 | `crates/game/src/app/session/menu_source.rs:128` `spawn_warm` | `menu-warm` | menu GPU pipelines | detached | none | none | B |
| 13 | `crates/game/src/app/session/menu_source.rs:210` `start_menu_source` (called `frame.rs:1394`) | `menu-source` | the menus' archive source (`open_key` `:81`) | `take_menu_archives` `:274`, `with_menu_archives` `:317` | `open_title_archives` opens on the frame (`campaign.rs:251`) | none | A |
| 14 | `crates/game/src/app/session/menu_source.rs:288` | `menu-spare` | spare archive handle | `Spare::Opening` taken by `take_menu_archives` | as 13 | none | A |
| 15 | `crates/game/src/app/session/mode_data.rs:37` `held` | `remix-mode-data` | RACE REMIX mode data | `self.reading` polled (`queries.rs:265`) | not read | none | A |
| 16 | `crates/game/src/app/session/online.rs:286` | `online-connect` | network connect | `Step::Connecting`, polled | error shown | none | D |
| 17 | `crates/game/src/app/session/online.rs:1196` | `online-race-connect` | network connect | `Step::Dialing`, polled | not read | none | D |
| 18 | `crates/game/src/app/session/lan.rs:560` | `lan-connect` | network connect | `Lan` step polled (`lan.rs:589`, `:682`) | not read | 5 in file, not read | D |
| 19 | `crates/game/src/app/session/campaign_editor.rs:357` `editor_save` | `campaign-save` | campaign folder write | `screen.saving` polled | message shown | none | D |
| 20 | `crates/game/src/app/session/foliage.rs:51` `build_race_foliage` | `foliage` | foliage GPU pipelines | pushed to `foliage_builds`; consumer not read | not read | none | A (consumer not read) |
| 21 | `crates/game/src/app/session/online/rejoin.rs:38` | `online-rejoin-probe` | network probe | `Step::Probing`, polled | not read | none | D |
| 22 | `crates/game/src/app/session/online/rejoin.rs:106` | `online-rejoin-connect` | network connect | polled | not read | none | D |
| 23 | `crates/game/src/app/session/endrace/prefetch.rs:252` `start_endrace_prefetch` | `endrace-prefetch` | EndRace disc open, screen read, `Renderer::new`, trophy previews | `take_endrace_prep` (`prefetch.rs:266`), on the finishing frame; `build_endrace` skips the frame while unfinished (`endrace.rs:51-58`) | `endrace_prep_args()?.run()` inline on the frame (`prefetch.rs:266-276`); web inline | `prefetch.rs:301` source scan | A |
| 24 | `crates/game/src/net_play/rejoin.rs:53` `begin` | `net-redial` | network redial | `self.task` polled | not read | none | D |
| 25 | `crates/game/src/custom_tracks.rs:139` | `oag-custom-tracks` | custom track survey (user files) | `self.task` polled | not read | `custom_tracks/tests.rs:149` (behaviour) | A |
| 26 | `crates/game/src/photo/writes.rs:38` | `photo-write` | photo file write | `Writes` waits on drop (`writes.rs:72`) and at `wait` (`:62`) | error reported | none | B (joined on drop) |

### raceplay

| # | Site | Task name | Prepares | Consumer, when | Fallback | Test | Shape |
|---|---|---|---|---|---|---|---|
| 27 | `crates/raceplay/src/load/audio.rs:51` | `race-banks` | sound banks read (disc) | `join` at `audio.rs:82` on the race-load worker (`load_view`) | `None` banks | none | C |
| 28 | `crates/raceplay/src/load/prefetch.rs:98` | `race-prefetch` | circuit read-ahead (disc) | handle dropped (`:106`); load reads what it does not hold | none, by design | none | B |
| 29 | `crates/raceplay/src/speed_plan.rs:770` `begin_speed_plans` | `speed-plans` | learned speed plans (CPU) | `ensure_speed_plans` `:705` joins without a finished check; called from `tick.rs:59` on the frame. Safe only because the load screen waits first (doc at `speed_plan.rs:696-698`) | learned inline (`speed_plan.rs:701-716`) | 3 in file | C |
| 30 | `crates/raceplay/src/load/sky_map.rs:25` | `race-sky-map` | sky map decode | `take` then `join` `sky_map.rs:50` on race-load | none | none | C |
| 31 | `crates/raceplay/src/load/pads.rs:91` | `race-pads` | pad models (read, GPU) | `join` `pads.rs:144` on race-load | none | none | C |
| 32 | `crates/raceplay/src/worker.rs:158` `spawn_with` | `race-load` | the whole race load | `LoadWorker::is_finished` `:217`, `join` `:228`, polled by the loading screen | load error shown | none | C |
| 33 | `crates/raceplay/src/timeline.rs:244` `open_within` | `oag-timeline` | replay timeline pass (CPU) | `collect` `:336`; `wait` `:330` (callers not read); `is_finished` `:321` | `Pass::Lost` | none | C |
| 34 | `crates/raceplay/src/scene/early.rs:305` `start_craft` | `scene-pipeline-requests` | GPU pipeline requests (early compile) | `finish` `:338` joins it inside `load_view` (`view.rs:1324`, race-load) | empty `EarlyPipelines` | none | C |

### sound

| # | Site | Task name | Prepares | Consumer, when | Fallback | Test | Shape |
|---|---|---|---|---|---|---|---|
| 35 | `crates/sound/src/pre_race_voice.rs:45` | `pre-race-voice` | flyby clip decode | `land_pre_race_voice(false)` polls per frame (`:91`); `(true)` at `:60` blocks, via `settle_pre_race_voice` `:59` (caller not read) | no clip | none | A (blocking path, caller not read) |
| 36 | `crates/sound/src/race_music.rs:325` | `label` (music fetch) | soundtrack fetch and decode | `poll_race_job`; `land` `:358` blocks only from `settle_music` (called by `capture.rs:477`, `headless.rs:774`, and `settle_if_dumping` `race_music.rs:827`) | failed fetch, logged | none | A (blocking path, caller partly traced) |
| 37 | `crates/sound/src/menu_music.rs:37` | `menu-music` | menu soundtrack decode | `poll_menu_job` `:147-155` per frame | not read | none | A |
| 38 | `crates/sound/src/pool.rs:500` `scan_discs` | `music-discs` | disc scan for music | `task.is_finished()` `pool.rs:513` | none | none | A |
| 39 | `crates/sound/src/survey.rs:62` | `music-survey` | soundtrack survey into `cell` | `cell.get()` `survey.rs:79`; `cell.wait()` `:100` (caller not read) | none | none | A (blocking path, caller not read) |
| 40 | `crates/sound/src/folders.rs:340` `start_within` | `music-folder` | custom folder scan | `is_finished` `folders.rs:379` within a deadline | none within deadline | none | A |

### audio

| # | Site | Task name | Prepares | Consumer, when | Fallback | Test | Shape |
|---|---|---|---|---|---|---|---|
| 41 | `crates/audio/src/output.rs:466` `ensure_binaural` | `oag-binaural` | HRTF build | detached, lands in mixer | none | none | B |
| 42 | `crates/audio/src/route.rs:180` | `audio-route` | audio route probe | `poll` `:155-167` | not read | none | A |

### Parallel helpers (`par_map`, waited for in one call)

`crates/mesh/src/mesh/sky_paraboloid.rs:60`, `crates/livery/src/own_shield.rs:36`,
`crates/music/src/omega.rs:427` (crate outside the five; listed because it is the same helper),
`crates/raceplay/src/speed_plan.rs:353` (helper; `:370` is its `join`). Shape C.

## 2. Frame-thread reads still present

"Frame" means the race frame, the menu frame or an on-enter path called from them. Confidence is
on the frame placement, read from the call chain. Nothing here is measured yet. The disc rows are
F1 to F8, F11, F14, F15 (11); the file-I/O rows are F9, F10, F12, F13 (4).

| # | Site | What | Frame path | Confidence |
|---|---|---|---|---|
| F1 | `crates/game/src/app/session/endrace/pure.rs:112` `build_endrace_pure` | `open_source` (disc open), then the pages are built (the words, `pure.rs:73`, depend on the race) | `endrace.rs:70-71` on the finishing frame. Pure is not prefetched: main `prefetch.rs:183` (`matches!(Touch \| Pure)` returns `None`); the branch `2048-endrace-hitch` keeps it at `prefetch.rs:249` (`Pure => return None`) | 95 |
| F2 | `crates/game/src/app/session/endrace/touch.rs:93` `build_endrace_touch` | `open_source` on the finishing frame | `endrace.rs:67`. Main excludes Touch too (`prefetch.rs:183`); the branch prefetches Touch (`prefetch.rs:250`) | 90 |
| F3 | `crates/game/src/app/session/campaign.rs:251-263` `open_title_archives` | `open_source` on the frame | `open_campaign_screens` `:31-32` from `open_campaign` `:27` and `campaign_editor.rs:52` | 85 |
| F4 | `crates/game/src/app/session/picker.rs:552-588` `open_picker` | `open_source` on the frame | `open_picker` is called on the press (`picker.rs:112`, `:313`) | 75 |
| F5 | `crates/game/src/app/session/picker.rs:179-189` `unlock_gate` | `open_source` before the track picker | `open_track_picker` `:77`, on the press | 70 |
| F6 | `crates/game/src/app/session/pure_chain.rs:87` `pure_locked_teams` (`with_menu_archives` at `:97`) | `with_menu_archives`, which opens on the frame when the spare does not match (`menu_source.rs:317-328`) | `open_ship_picker_for` `picker.rs:276` | 65 |
| F7 | `crates/game/src/app/session/campaign.rs:825-860` `resolve_campaign_ai_skill_scale` | `Archive::open` (`:842`) and `Archives::open` (`:860`) per cell launch | called from `campaign.rs:708` on launch | 75 |
| F8 | `crates/game/src/app/session/launch2048.rs:66` | `with_menu_archives` for a downloadable cell's tiers | on the launch path; spare fallback | 55 |
| F9 | `crates/game/src/app/session/draw.rs:1081` then `crates/game/src/screen.rs:212-226` `Catalogue::poll` | `read_dir` and `stat` per `.wgsl`, plus parse of changed files (file I/O, not disc) | every 60 frames on the frame loop | 90 |
| F10 | `crates/game/src/app/session/replays.rs:70-71` `replay_choices` → `crates/game/src/replays.rs:269` `list` → `read_head` `:231-233` | `read_dir` and a 64 KiB head read per save file (file I/O, not disc) | on menu open (`menus.rs:1401`, `replays.rs:152`) | 80 |
| F11 | `crates/game/src/app/session/language.rs:58` `resupply_language` → `crates/game/src/boot.rs:413` `load_shell` (`:425` `open_source`) | full shell reload | from `mods_page.rs:141` (language switch); the mid-race case is open item 4 of `render-thread-io-after-the-finish-frame-fix.md` | 70 |
| F12 | `crates/game/src/app/session/shot_open.rs:163-164` `read_watchable` | `std::fs::read` of a replay or shot (file I/O) | on open, `shot_open.rs:198` | 65 |
| F13 | `crates/game/src/app/session/picker.rs:279` `open_ship_picker_for` | `records::load()` (save file read, file I/O) | on the press, in the same function as F4 and F6 | 70 |
| F14 | `crates/game/src/title_lists.rs:79` `catalogue` | `open_source` per catalogue | `launch_keys.rs:199`, `:232` on launch; `queries.rs:155`, `:383` | 45 (caller thread not confirmed) |
| F15 | `crates/game/src/app/session/placeholder.rs:66-79` `finish_launcher_placeholder` | `open_source` after a failed launch | `load.rs:95`; `finish_loading` `load.rs:234` (frame thread not confirmed) | 50 |

Checked and **not** frame reads: `unlock_movie.rs:71` (`open`, runs in `clip::Player::spawn`,
row 5); `preview.rs:746` (`open_archives`: callers are `team_hull.rs:100` on the worker, `unlock_movie.rs:72`
on the worker, and `capture/preview_pass.rs:74`, capture only); `water_setting.rs:63-79` (called from
`headless.rs` only); `rumble.rs:136-147` (probe); `raceplay/src/load/*` (race-load worker);
`sound/src/folders.rs:186`, `:225` (inside the worker closure at row 40).

Not traced, so no row: `crates/game/src/loading/track.rs:41-103`, `crates/game/src/sound.rs:32`,
`crates/raceplay/src/pilots.rs:624,826,852` (called from `start.rs:477`, race start, thread not
confirmed), `crates/mesh/src/mesh_render/astc.rs:300`, `crates/raceplay/src/foreign/art.rs:360`.

**Raw count.** A token pass (`open_source(`, `open_title_archives(`, `with_menu_archives(`,
`open_archives(`, `load_shell(`, `Archive::open(`, `Archives::open(`, `open_file(`, `read_entry(`,
`read_name(`, `read_texture(`, `read_font(`, `locate(`, `std::fs::read`, `read_to_string(`,
`read_dir(`, `File::open(`) over the production `.rs` files of `crates/game`, `crates/raceplay`,
`crates/sound`, `crates/ui`, `crates/ui-screens`, `crates/hud` and `crates/mesh`, with tests and
comment lines dropped, gives **354 lines** before any worker exclusion. Top files: `raceplay/src/load/environment.rs` 11,
`game/src/boot/screens.rs` 10, `raceplay/src/hud.rs` 9, `raceplay/src/assets.rs` 9,
`game/src/campaign.rs` 9, `game/src/app/session/campaign.rs` 9. Most of those are on the race-load
worker or the boot path, which is why the ratchet needs the worker exclusions in section 4(b) to
be usable. The hit list is re-derivable with the pattern above.

## 3. The shapes

Every row above has one shape.

- **A. Start, poll, take or fall back.** Rows 2, 3, 5, 7, 8, 9, 10, 11, 13, 14, 15, 20, 23, 25, 36,
  35, 37, 38, 39, 40, 42. Each start is a `Task`, a later frame polls `is_finished`, and `join`
  takes it. Fallbacks differ: inline build (13, 23), skip (2), stay pending (10), none (30, 31 are
  C). Rows 35 and 39 also have a blocking take (`settle_*`), and row 36 has one from `settle_music`,
  each with a caller that was not fully traced. Row 10 is the cleanest case: a bounded wait
  (`finished_within`, 8 ms) on the frame, then keep pending. Row 23 is the closest to a template:
  `Prepared::Disc` or inline, with a test that greps the source.
- **B. Detached, fire and forget.** Rows 1, 4, 12, 28, 41, and 26 (its wait happens on drop). No
  consumer; a panic is swallowed or the result lands in a sink. These need no take. Saves need a
  flush on quit (`render-thread-io-after-the-finish-frame-fix.md`, item 2).
- **C. Joined at a point the load owns, or joined by the frame.** Rows 6, 27, 29, 30, 31, 32, 33,
  34 and the `par_map` helpers. Most block by design on the race-load worker or the load screen.
  Two block the frame on purpose or by caller: row 6 (`on_big_stack` joins at once, so the frame
  waits for the whole stage build on the loading path) and row 29 (`ensure_speed_plans` joins
  without a finished check, called from `tick.rs:59`; safe only because the load screen waited).
  Row 10's 8 ms wait is the only bounded one on the frame.
- **D. Network and save state machines.** Rows 16, 17, 18, 19, 21, 22, 24. Polled state machines;
  not disc reads. Keep them out of both the interface and the ratchet.

Why one mechanism is still worth it: shape A is where every disc-prep fix has repeated itself
(rows 2, 10, 23, 13 and 14), each with its own inline fallback, its own log line and its own
source scan. It is also where the frame-thread reads come from when a fix is missing: F1 to F6
are all "the take was not prepared, so the frame opens". Shapes B, C and D need no interface.

## 4. Proposal (ranked)

Ranking is by player-visible stall prevented per unit of work. The brief's order was
(a) interface, (b) ratchet, (c) migration. I put the ratchet first because it is cheap and stops
new frame reads at once, and the interface second because its design should be shaped by two
migrations (F1 and F3), not by the first one.

### (b) A frame-read ratchet first: `scripts/check-frame-thread-reads.py`

Shape: copy `scripts/check-wgpu-reach.py`. A frozen `BASELINE` of counts per file, a count may fall,
not rise, `--table` and `--selftest`.

What it counts: the token list of section 2 in every production `.rs` file of the seven crates,
comments, strings and `#[cfg(test)]` dropped.

Exclusions, each a named rule so they are reviewable:

- Lexical: a match inside the closure argument of `Task::spawn(`, `spawn(`, `spawn_scoped(`,
  `on_big_stack(`, `par_map(` is not counted (brace matching, as the wgpu script's proxy does).
- File-wide, `WORKER_FILES`: `crates/raceplay/src/load/` only. It runs wholly on the race-load
  worker, which is documented (`docs/architecture/race-load-transition.md`). Not `sound/`: the
  music files mix worker and frame calls, so sound gets per-function names instead
  (`WORKER_FNS`, starting from the functions that the spawns in rows 35 to 40 call).

"Frame-thread module": a static check cannot know which function runs on which thread. The rule
therefore does not decide reachability. It counts calls outside worker closures per file, and the
baseline freezes the count.

False positives, stated: (1) worker-only helpers in counted files, such as `team_hull.rs`
`Reader::model` (`:98-112`), `picker_stage/read.rs` `ReadJob::run` (`:130`) and
`endrace/prefetch.rs` `EndRacePrepArgs::run`. They get baseline rows; they fail only when they
grow. (2) A helper that takes an already-open `Archives` does not show who opened it. False
negatives: a disc read through a function pointer or trait object, and any read in a crate not
listed. The count is a proxy, not a proof, and the 354-line raw count in section 2 shows how much
the exclusions carry.

Runtime complement, needed because (b) cannot show frequency: a thread-local marker in
`oag-thread` (the leaf that `oag-game`, `oag-source` and `oag-assets` all reach), set by the frame
loop. Where `oag_source::title::open_source` and `oag_assets::Archive::open` run with the marker
set, they log at `debug` and count "frame-thread disc open", visible in `--frame-log`. Opens are
rare, so the cost is one thread-local read per open. Web has one thread, so the marker is always
set there and the count there is not meaningful (not measured).

Risk: none to the simulation (`scripts/`, the thread-local, no sim crate touched). Size S (60),
confidence 65 for the static count, 80 for the runtime count.

### (a) One prepare-before-show interface in `oag-thread`

Shape. `oag_thread` is the leaf every worker-using crate already reaches, so the type belongs
there. Sketch, not a commitment:

- `Prepared<T>`: a `Task<T>` with a name, a `fallback: Box<dyn FnOnce() -> T>` (the inline build)
  and an `Outcome` on take: `Ready(T)`, `Fallback(T)` (warned once, with the name, by this type),
  `Pending` (not finished, and the caller said it can wait). On web the task is inline, as `Task`
  already does (`crates/thread/src/lib.rs:154-166`).
- Stage declaration: a stage lists its prepares on enter as `Need::Required(name)` (the stage does
  not show until ready, with a deadline that then falls back) or `Need::Optional(name)` (shown at
  once; the fallback is the inline build). The session keeps the table; `draw` shows the stage's
  loading state while a required one is pending.
- GPU warm-up spread: `gpu_workers::Guard` already moves pipeline builds to a worker (rows 2, 13,
  23, 34). The remaining frame cost is the inline fallback. Spread it with a budgeted queue drained
  on the frame, at most N items per frame, with N from a measured per-item cost. Measure before
  choosing N.

Acceptance for a later lane: one `Prepared` type with one warn; the per-screen source scans
(`prefetch.rs:301`, `modes_tests.rs:233-261`) replaced by one behavioural test per shape that
forces the fallback and checks the frame count; F1 and F3 moved onto it.

Risk: no simulation crate touched; determinism is not affected. Keep row 32 (the race load) as it
is; moving a site onto the load changes its join order, not its arithmetic. Size M (50),
confidence 60.

### (c) Migration order

Each step is one lane, in this order, each with its acceptance.

1. **Ratchet in observe mode, plus the runtime counter (b).** Counts recorded; the check fails on
   growth only. Size S (60). Acceptance: `just check-frame-thread-reads` exits 0 at the baseline;
   adding a disc open to `build_endrace_pure` turns it red (the break-it check); a Pure race and a
   Touch race each log exactly the frame-thread opens of F1 and F2 (today's count: one each,
   expected, to be confirmed by the counter).
2. **Pure and Touch end-race pages (F1, F2).** The branch `2048-endrace-hitch` (f8c488d03) prefetches
   Touch (`prefetch.rs:250`), which closes F2 once it lands; it keeps Pure excluded
   (`prefetch.rs:249`), so F1 stays. For Pure, give the worker the archive open only: the page's
   words (`pure.rs:73`) depend on the race, the disc open (`pure.rs:112`) does not. Size S-M (45),
   confidence 70. Acceptance: the runtime counter reads 0 for both end-race paths, and `prep` on
   the finishing frame is under 2 ms by the method in `docs/rendering/frame-thread-cpu.md`
   ("The finish frame"), with a Pure image. Use the same 2 ms bar as the existing thread's item 1.
3. **Campaign and picker opens (F3, F4, F5, F6, F7).** Put RACE CAMPAIGN, the track picker's
   `unlock_gate` and the Pure team gate on the menu source's spare (`menu_source.rs:210, 274, 317`),
   so the open is off the frame. Size M (50) for the five together, confidence 60. Acceptance: the
   counter reads 0 on the press that opens each screen; Deck numbers follow the existing picker
   method (`frame-thread-cpu.md`, "A picker's opening read").
4. **Per-second and per-open file reads (F9, F10, F12, F13).** Move `Catalogue::poll` to a worker
   (read-only, so a worker that reports changed files is enough), and the replay list,
   `read_watchable` and `records::load` to a `Prepared`. Size S (40), confidence 75.
5. **Language switch (F11).** Route `resupply_language`'s `load_shell` through the same spare; the
   mid-race case stays on its own thread (`render-thread-io` item 4). Size M (55), confidence 50.
6. **Extract the interface (a)** after steps 2 and 3 have used it twice. Size M (50), confidence 60.
   Doing it first would be a speculative abstraction over one user.

## Step 2 done: `Prepared<T>`

`oag_thread::prepared::Prepared` covers shape A (`docs/architecture/frame-thread-reads.md`,
"Moving a read off the frame"). Rows 2 (`team-hull`) and 23 (`endrace-prefetch`) use it; the
source scans of row 23 stay. Frame times at both sites were unchanged (2026-12-14, release, headless,
three interleaved runs each).

Not built: the budgeted per-frame GPU warm-up spread of section 4(a). Neither migrated site
does GPU work on the frame, so it has no caller. Build it with the first site that does, and
measure the per-item cost before choosing the number per frame.

Remaining shape-A rows for later moves: 3, 5, 7 to 11, 13 to 15, 20, 25, 35 to 40, 42. Row 10
(`picker_stage/read.rs`) has its own `finished_within`, which `Prepared::wait_within` replaces.

## Step 1 done: ratchet and runtime counter

`just check-frame-thread-reads` and the debug-build counter `oag_thread::frame` are in; the design,
rules, blind spots and the 2026-12-14 runtime table are in
`docs/architecture/frame-thread-reads.md`. Rank of what the runtime counter shows, most reads
first: F11 language switch (dozens of reads), F14 `queries.rs` opening every disc image on the
search path (the biggest surprise, and it happens on menu queries), F1 Pure end of race (five
title sources, not one), F3 campaign screens, 2048 `hosted_map.rs:244-245` (new), the Pure chain
pages (new), `load.rs:416` after a language switch (new), `auto_replay.rs:100` at race finish
(new). F2 is closed on main: no finishing-frame read on Pulse, HD or 2048.

Static count false positives, stated: most `oag-raceplay` rows run on the race-load worker, and
`endrace/prefetch.rs` `run` is both a worker body and the frame's fallback.

## Open

- Inventory rows whose consumer or fallback was not traced: 3, 9, 11, 15, 17, 20, 21, 22, 24, 25,
  42 (and 12 and 35 only partly). Each says so in its cell. None is confirmed as a frame-thread disc
  read; check each before a migration that touches it.
- F15 hinges on which thread calls `finish_loading`; no walk reached it. F9, F12, F4, F5 and F6 were
  not exercised either.
- No number is measured on this page. The 2 ms bar and the 8 ms bound (row 10) are targets and a
  chosen bound, not observations.
- `preview.rs:746` is capture-only through `capture/preview_pass.rs:74`; that file was not traced
  beyond its call site.

## Next Steps

1. Lane `frame-reads-fix`: move the reads off the frame onto `Prepared`, in the order of "Step 1 done" above; lower
   each file's `BASELINE` row as its read goes. Acceptance is the runtime counter reading nothing on
   the press or frame in question (`oag-game <image> --no-audio --drive "..."`).
