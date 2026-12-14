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
use `oag_thread::Task` directly.

## What a run showed, 2026-12-14

Debug build, `--drive` over Pulse (PSP EU), HD/Fury (PS3 EU), 2048 (Vita) and Pure (PSP EU):
boot, a race to a wreck and its end screens, the Pulse campaign, language switch, records, mods and
extras pages. Line numbers are those of the run.

| Runtime site (call path) | Static count | Inventory | What |
| --- | --- | --- | --- |
| `queries.rs:155`, `:383` -> `title_lists.rs:79`, `:170` | counted in `title_lists.rs` | F14 | the menus open every disc image on the search path for a list query |
| `language.rs:89` -> `boot.rs:418`, `:425` and the shell load | counted in `boot.rs`, `boot/*.rs` (`read_every_name`, `packs_from_defaults` missed by the first list) | F11 | disc open and dozens of reads on the press |
| `endrace/pure.rs:110`, `:114`, `:122` | counted (`packs_from_defaults` missed at first) | F1 | the finishing frame opens the DLC packs and five titles' sources |
| `campaign.rs:119` -> `campaign.rs` screen reads | counted in `campaign.rs` | F3 | the campaign's screens read on the press (the open came from the menu spare) |
| `session/campaign.rs:841` | counted | F7 | AI skill scale on launch |
| `replays.rs:187`, `:246`, `profile.rs:29` (from `menus.rs:1266`, `music.rs:33`, `picker.rs:279`) | counted (the site is the hook, one line above the read) | F10, F13 | replay listing, records and music files |
| `race_stage/auto_replay.rs:100` | counted in `replays.rs` | new | a replay folder listing when a race finishes |
| `hosted_map.rs:244`, `:245` (2048) | counted in `campaign.rs`, `boot/reveals2048.rs`; `hosted_map.rs` itself has no row | new | the hosted map's archive opens and reads |
| `pure_chain.rs:36`, `pure_chain_stage.rs:68` (Pure) | counted in `campaign/pure_*.rs`, `preview.rs` (`read_image` missed at first) | new | the pure chain pages read the disc |
| `load.rs:416` (after a language switch) | counted in `loading/assets.rs` | new | loading-screen assets |
| `boot/campaign2048.rs:24` | **uncounted**: `oag_2048::campaign::xp_tables` takes an open archive | new | 2048 rank table |

The other direction, a counted read that never runs on the frame: most of the `oag-raceplay` rows
(the race-load worker) and most of `boot/` (before the first frame). No walk separates those from a
read that simply was not reached, so the rate is not measured.

No read came from the finishing frame of Pulse, HD or 2048. The race start's reads are on the race-load worker and are not reported, which is the point of the mark.

The runs found four reader calls the first token list missed: `read_every_name`, `read_following`,
`read_image` and `packs_from_defaults`; all are tokens now, with the other archive read methods.
What the ratchet still does not count among the sites seen is a helper taking an open archive
(`oag_2048::campaign::xp_tables`).

Not exercised: the replay viewer and shot open (F12), the screen catalogue's per-second poll (F9,
it runs only with a user screen folder), the launcher placeholder (F15) and the picker's own disc
opens (F4, F5, F6), which the menu spare answered in these walks.
