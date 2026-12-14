# Frame-thread reads

A disc, archive or file read on the thread that draws frames is a stalled frame. Two tools keep
track of them: a static ratchet that stops new ones, and a debug-build counter that shows the ones
a run really makes. Neither is a proof; each covers the other's blind spot.

## The ratchet: `just check-frame-thread-reads`

`scripts/check-frame-thread-reads.py` counts read calls (its `TOKENS`) in `oag-game`,
`oag-raceplay`, `oag-sound`, `oag-ui`, `oag-ui-screens`, `oag-hud` and `oag-mesh`, and freezes the
count per file in `BASELINE`. A count may fall, never rise. What is left out is one named rule
each: function definitions, test code, the arguments of `spawn`, `spawn_scoped`, `on_big_stack`
and `par_map`, `WORKER_FILES` (`crates/raceplay/src/load/`) and `WORKER_FNS` (named functions a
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
them. In a release or browser build `note_read` and `frame_began` compile to nothing.

To see what a walk reads, drive it without a window:

```
oag-game <image> --no-audio --drive "boot; select racebox; press cross; ..." 2>&1 | grep 'frame-thread read:'
```

Blind spots: `std::fs` reads outside the hooked sites, reads inside a crate that does its own file
access (a music file, a movie), and a frame that only waits on a worker (`Task::join`).

## What a run showed, 2026-12-14

Debug build, `--drive` over Pulse (PSP EU), HD/Fury (PS3 EU), 2048 (Vita) and Pure (PSP EU):
boot, a race to a wreck and its end screens, the Pulse campaign, language switch, records, mods and
extras pages. Line numbers are those of the run.

| Runtime site (call path) | Inventory | What |
| --- | --- | --- |
| `queries.rs:155`, `:383` -> `title_lists.rs:79` | F14 | the menus open every disc image on the search path for a list query |
| `language.rs:89` -> `boot.rs:418`, `:425` and the whole shell load | F11 | disc open and dozens of reads on the press |
| `endrace/pure.rs:110`, `:114`, `:122` | F1 | the finishing frame opens the DLC packs and five titles' sources |
| `campaign.rs:119` -> `campaign.rs` screen reads | F3 | the campaign's screens read on the press (the open came from the menu spare) |
| `campaign.rs:841` | F7 | AI skill scale on launch |
| `replays.rs:71`, `menus.rs:1266`, `music.rs:33`, `picker.rs:279` | F10, F13 | replay listing, records and music files |
| `race_stage/auto_replay.rs:100` | new | a replay folder listing when a race finishes |
| `hosted_map.rs:244`, `:245` (2048) | new | the hosted map's archive opens and reads |
| `pure_chain.rs:36`, `pure_chain_stage.rs:68` (Pure) | new | the pure chain pages read the disc |
| `load.rs:416` (after a language switch) | new | loading-screen assets |

No read came from the finishing frame of Pulse, HD or 2048. The race start's reads are on the race-load worker and are not reported, which is the point of the mark.

The runs found four reader calls the first token list missed: `read_every_name`, `read_following`,
`read_image` and `packs_from_defaults`; all are tokens now, with the other archive read methods.
What the ratchet still does not count among the sites seen is a helper taking an open archive
(`oag_2048::campaign::xp_tables`).

Not exercised: the replay viewer and shot open (F12), the screen catalogue's per-second poll (F9,
it runs only with a user screen folder), the launcher placeholder (F15) and the picker's own disc
opens (F4, F5, F6), which the menu spare answered in these walks.
