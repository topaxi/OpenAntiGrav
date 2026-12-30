# Frame-thread reads

A disc, archive or file read on the thread that draws frames is a stalled frame. Two tools keep
track of them: a static ratchet that stops new ones, and a debug-build counter that shows the ones
a run really makes. Neither is a proof; each covers the other's blind spot.

## The ratchet: `just check-frame-thread-reads`

`scripts/check-frame-thread-reads.py` counts read calls (its `TOKENS`) in `oag-game`,
`oag-raceplay`, `oag-sound`, `oag-ui`, `oag-ui-screens`, `oag-hud` and `oag-mesh`, and freezes the
count per file in `BASELINE`. A count may fall, never rise. What is left out is one named rule
each: function definitions, test code, the arguments of `spawn`, `spawn_gpu`, `spawn_scoped`,
`on_big_stack` and `par_map`, `WORKER_FILES` (`crates/raceplay/src/load/`) and `WORKER_FNS` (named functions a
worker calls, in files that mix both).

It cannot know which thread runs a function, so much of the baseline is read off the frame: most of
`oag-raceplay`'s rows run on the race-load worker, and `oag-game`'s `boot/` runs before the first
frame (and on the frame during a language switch). A count is a ceiling on coupling, not a list of
stalls.

## The counter: `oag_thread::frame`

The host marks the drawing thread (`mark_frame_thread`) and `Session::frame` calls
`frame_began`. From then on `oag-disc` (opens and reads), `oag-assets` (loose archives) and a few
`std::fs` sites in `oag-game` report through `note_read`. A debug build logs, once per call site:

```
frame-thread read: disc open at crates/game/src/title_lists.rs:79, from crates/game/src/app/session/queries.rs:155 (...)
```

The site is the innermost frame outside the reading crates and the title packages; `from` is the
session code that led there. `on_big_stack` and `par_map` carry the mark, since the frame waits for
them (so `oag_sound::probe` also warns for music work in a `par_map` the frame waits on). In a
release or browser build `note_read`, `frame_began` and the reporter compile to nothing; the mark
itself stays, as the sound probe needs it.

A call site costs a captured backtrace on the frame thread (20 microseconds to 2 ms measured in a
debug build); symbolising one took up to 224 ms and so happens on a reporter thread, which
`flush` waits for before the game exits. A menu walk's longest frame read 43 to 49 ms with the
counter on and with it off (three runs each, 2026-12-14).

To see what a walk reads, drive it without a window:

```
oag-game <image> --no-audio --drive "boot; select racebox; press cross; ..." 2>&1 | grep 'frame-thread read:'
```

Blind spots: `std::fs` reads outside the hooked sites, reads inside a crate that does its own file
access (a music file, a movie), and a frame that only waits on a worker (`Task::join`).

## Moving a read off the frame: `oag_thread::prepared::Prepared`

Work that is started ahead and taken by a later frame goes through `Prepared<T>`: `spawn` (or
`spawn_gpu` for a job that holds `wgpu` handles, which registers it with `gpu_workers`),
`is_ready` for a frame that must not wait, `wait_within` for one that would rather wait a few
milliseconds than show nothing (no wait in the browser), and `take_or_else`, which names the
fallback at the point the value is needed. A panic is logged once, under the job's name. A
build that must happen in place (the web, where `wgpu` types are not `Send`) is
`Prepared::ready`. The end-of-race pages (`session/endrace/prefetch.rs`) and 2048's Select Team
hull (`team_hull.rs`) use it. The ratchet counts `spawn_gpu(` closures as worker code.

A detached write, a join that a load owns and a network state machine are not this shape; they
use `oag_thread::Task` directly (the replay writer, the music-place writer).

What the session reads this way, each polled once a frame by `session/preps.rs` or its own
stage, with the longest a press waits for it, half a 60 Hz frame (`PRESS_WAIT`, chosen):

| What | Where |
| --- | --- |
| Replay folders, the WATCH row's file, a dropped screenshot, the screen filters | `session/preps.rs` |
| A language or mod reload, and the loading screen's assets | `session/preps.rs` |
| A title's catalogue and mode data, for the menus' list rows | `session/disc_data.rs` |
| The campaign screens (Pure's chain too), and each circuit's `stats.xml` | `session/campaign_read.rs`, with the next read started ahead: of the press, while a page with RACE CAMPAIGN is up, and of a return |
| Pure's row art | `campaign/pure_art.rs` |
| Pure's end-of-race pages | `session/endrace/prefetch.rs` |

Disc-static data is read once by the boot and kept on the shell: 2048's campaign map tables
(`boot/reveals2048.rs`, `MapReads`) and Pure's list campaign (`campaign/pure_list.rs`,
`PureDisc`). The records and saved music place are taken from what the session already holds.

A campaign screen therefore opens on a later frame after its press, the menus running until then;
a dropped screenshot, a language switch and a row's art likewise. On the web every job is made
in place, as `Task` does.

**The menus' list rows** (`session/disc_data.rs`, `session/queries.rs`): one read a source,
kept until the mods are rebuilt, since the catalogue is read through the enabled mods' entries.
While a source is being read, the TRACK, TEAM and VARIANT rows that come from it are empty,
not the previous title's list, and keep their saved pick. A launch pressed then waits for the
read and takes the saved pick, or the first circuit where the disc has none by that id.

## What a run showed

Debug build, `--drive`: `crates/game/tests/drive_ground_truth/frame_reads.rs` walks Pulse's
menus, campaign, a language switch and a race to its end pages, RACE REMIX's rows and a
launch off them, HD's campaign screens, Pure's chain and a race, and 2048's race and campaign
map, and requires no `frame-thread read:` line. Before the moves (2026-12-14) the same walks
logged, most lines first: the language switch's `boot::load_shell`, the menus' list queries
opening every disc on the search path, the campaign screens, Pure's end of race and chain,
2048's map tables, the records and music files, and the replay listing.

Release build, the longest frame of one headless walk, three runs each side interleaved,
desktop load 6 to 12. Before: the largest `frame-spike total` (`--frame-log`,
`OAG_PHASE_SPIKE_MS=0`). After: the larger of that and the time the frame spent taking in landed
reads, which runs before the phase clock starts and was timed by a temporary line around
`poll_preps` (a later measurement needs the same):

| Walk | Before, ms | After, ms |
| --- | --- | --- |
| HD, RACE CAMPAIGN press | 146, 149, 143 | 14.2, 9.7, 13.5 |
| Pulse, LANGUAGE to French | 154, 129, 166 | 6.0, 8.1, 5.6 |

A landing frame still does the GPU half (a sheet upload, the new screen's renderer), under one
60 Hz frame at these two sites, so no per-frame GPU warm-up budget is built.

A return to a campaign (`RETURN TO GRID`) takes a read started when the race finished, so it
does not wait for the disc. The read is dropped as a race loads, so no race holds a second copy
of the screens' sheet. The frame that returns is still long (HD, release, about 470 ms at load 50,
before and after): the race's teardown is about 160 ms of it, showing the screen about 50 ms,
the rest unattributed.

Release build, the calling thread's time for one source's list, three processes each, taken
under a load average of 40 to 63 (2026-12-22), so upper bounds. Cold drops the source from the
page cache first. "Read in place" is `title_lists::catalogue` on the caller, which is what a list
cost before the memo; "memo" is TRACK and TEAM together through the menus' own query.

| Source | Read in place, cold, ms | Read in place, warm, ms | Memo, first ask, ms | Memo, read, ms |
| --- | --- | --- | --- | --- |
| Pure | 38 to 95 | 28 to 39 | under 0.07 | under 0.02 |
| Pulse | 31 to 41 | 19 to 34 | under 0.08 | under 0.04 |
| 2048 | 63 to 99 | 35 to 53 | under 0.08 | under 0.04 |
| HD | 42 to 84 | 15 to 60 | under 0.08 | under 0.05 |

## Still on the frame

Rare paths, counted by the ratchet where the token is there:

- The selection screens' own disc open and unlock gate, used when the menus' source is not
  there: a failed open, the web build, and a cross-disc mod campaign's Ship Select, which reads
  the home source (`session/picker.rs`, `open_picker`, `unlock_gate`).
- The launcher placeholder's open after a failed launch (`session/placeholder.rs`).
- A Pure launcher pick reads the loading screen's pictures there with the rest of its assets
  (`loading/pictures.rs`): the 2.6 MB executable off the disc, about 50 ms (release, warm,
  2026-12-25).
- The PLAYER TAG screen's own two reads (`session/pilot_editor.rs`).

Uncounted by the ratchet: `oag_2048::campaign::xp_tables` takes an open archive; `std::fs`
calls outside the hooked sites (KEEP's copy, DELETE).
