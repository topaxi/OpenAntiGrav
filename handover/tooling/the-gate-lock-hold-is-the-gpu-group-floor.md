---
status: measure
titles: [all]
updated: 2026-12-22
summary: "gpu-vram group is the gate hold floor; launch CPU is the lever (MENU BACK folding is used up); foliage and masked pipeline sets next"
size: M (45)
difficulty: medium (40)
---

# The gate lock hold is the `gpu-vram` group's floor

`docs/architecture/gate-wall-time.md` moved the compile out of the gate lock
(`gate-affected` hold 152 s to 89 s) and left the other half: a member's
`test-data-affected` holds the lock for 559 to 598 s when it selects the game and
raceplay packages, and the CPU is idle for most of it (load 4 to 14 on 24
threads).

## Open

- **The group is the floor.** In a 2,068-test selection 321 tests are in the
  `gpu-vram` group, 1,788 s summed; at the cap of 4 that is 447 s of the 552 s
  wall clock. A replay of the run's durations through a 24 slot scheduler gives
  514 s as queued, 506 s with the group first and 719 s last, so nextest
  priority is worth at most 8 s.
- **Where the group's seconds are.** `campaign_cursor_ground_truth` 210 s (33
  tests, mean 6.4 s), `drive_ground_truth` 193 s (24, 8.0 s),
  `pause_menu_ground_truth` 186 s (26, 7.2 s), `net_rejoin_ground_truth` 113 s
  (3), `photo_mode_ground_truth` 103 s (14), `footer_hint_ground_truth` 83 s
  (14). A typical test is one `oag-game --drive` launch. Where those 6 to 8 s go
  inside one launch is not measured (boot to first frame is 0.3 s on Pulse PSP,
  `docs/architecture/load-time.md`, so it is the script's ticks or the
  launch's own load).
- **The lead's slices are close to it as well**: 181 to 210 s of wall clock per
  slice against 118 to 133 s of group floor.

- **2026-12-22 (`gate-walltime-12`).** The group is 3,459 s summed in a lead run (3,572
  before, at another load). `shield_shell_scroll` 1,642 to 781 G and the log mutex the
  pipeline threads fought over are done. Every 2048 `--screenshot` run at a late
  `--anim-seconds` decodes the screen movie from its start: hold it with
  `[graphics] advert_cards = "off"` where no assertion looks at a screen.

## Next Steps

1. **The race build's pipelines are still about 29 % of a racing launch's samples**
   (104 distinct for Pulse PSP after the fourth round, 158 before,
   `docs/architecture/load-time.md`, "Fourth round"; 31 are bound in a race that
   fires no weapon). No safe disk cache exists. What is left needs a role or a
   rebuild on a setting change: the four `foliage` pipelines (4 % of samples, drawn only
   under `graphics.scenery_sort = depth`, which changes mid-race), the masked and culled
   solid sets, and a role for the absorb overlay (alpha-over only) and the shine pass.
   Measure with `perf record -e cpu-clock:u --call-graph fp` on a frame-pointer build
   and `perf report --no-inline --children --sort sym -g none`; the count is a
   counter at `pipeline_cache::cached_pipeline`'s miss and a set filled at each
   `set_pipeline`.
2. **The other archives' identify work** (`oag_sound::identify`, `menu_source`'s
   job, `launcher::examine`) still opens each archive's table once per process
   (45 archives, `match_paths_to_entries` 12 % of a menu launch after the
   shared parse) and the CHD handle of every disc in `data/images/`
   (`Chd::open`'s map CRC 11 %, the disc identify's LZMA hunks 16 %). A cache of
   the survey on disk, keyed by file identity, would remove them from every launch;
   it needs an invalidation story.
3. **PS2 music decode under `--no-audio`** is 36 % of a PS2 launch (the CHD's LZMA
   hunks of `PS2MUSIC.WAD`, on `menu-music` and `race-music`). The null mixer keeps
   the song selection (the marquee) and advances a song by the `Sound`'s length, so
   skipping the read changes what is drawn unless a length-only `Sound` comes from
   the WAD's index: a decision for the audio owner, not a quiet change.
4. **Cap 8 on a card of 12 GiB or more.** Cap 6 is wired
   (`scripts/gpu_vram_cap.py`, `docs/architecture/gate-wall-time.md`, "The cap follows the
   card"); 8 ran a further fifth faster (271 and 248 s against 359 and 313 s) with a worst
   card peak of 13,449 MiB of 16,368. Decide on a margin for an emulator beside the run, or
   probe the card's free memory at the start and pick 8 only above a floor. Measure with
   `GPU_VRAM_CAP=8 just test-data-affected`. The detection is untested on the 8 GiB notebook
   (`ssh nobby` timed out): run `python3 scripts/gpu_vram_cap.py` there, it must print nothing
   and say `4 at once`.

Measure with `just test-data-affected` on a branch that touches `oag-render`
through `scripts/gate-run.sh` (`gate-times.tsv` holds the hold) and the
per-module sums from its log (`docs/architecture/gate-wall-time.md`).
