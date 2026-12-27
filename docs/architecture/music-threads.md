# Where music work runs

**The frame thread never reads, lists or decodes music.** Every disc read, soundtrack
listing and decode in `oag-sound` runs on a worker (`oag_thread::Task`: a thread natively,
a Web Worker in the browser), and the frame thread only polls. A result that lands late
starts the music a little late; no frame waits for it. The design stays whole-buffer: a
worker decodes a whole track into one `oag_audio::Sound`, as before, because seek indexes
that buffer (progressive decode was turned down for that reason).

## The paths

| Path | Worker | What the frame thread does |
| --- | --- | --- |
| Music survey (which releases exist; a PSP or PS2 boot lists its soundtrack and opens every image on the search path to find the other one) | `music-survey` (`MusicDiscs::survey_in_background`) | nothing; the discs read as "not known yet" until it lands |
| Front-end music and HD's mix tables (`Audio::start_music`) | `menu-music` (`menu_music::MenuJob`) | starts the loop on the tick it lands; a race already started keeps it for after the race |
| A race's first track at launch (`Session::launch_race`) | `race-music` (`MusicFetchWorker`), none when the track is already in `race_cache` (`Audio::race_music_fetch`) | `finish_race_music` applies it, or a later tick does; a cached track is applied by `start_race_music` at the hand-off with no fetch |
| `start_race_music` (`--race`, a resume from the menus) | `race-music`, unless the track is already decoded | a decoded track (the usual resume) starts at once from `race_cache` |
| Next track (prefetch) and a track boundary | `oag-background` | the prefetch is handed over at the boundary, never joined |
| The music pool: other titles' discs (`oag_sound::pool`) | `music-discs`, apart from the survey | nothing; the MUSIC page's rows fill in as it lands |
| A configured music folder (`oag_sound::folders`) | `music-folder`, one per folder, detached | nothing; a status (`SCANNING`, a count, `SLOW OR NO ANSWER`, the error) the MUSIC page polls |
| `MUSIC SOURCE` switch | `menu-source` / `race-source` | applies a held sound at once, else polls |
| A saved place (`Audio::restore_race_music`) | the race's `race-music` fetch | checks it on the spot only if the listing is already known; otherwise the fetch checks it and logs the verdict |

Which track a race fetch is for is a `RacePick`: a known index, "the track after this
one", a run's first race (one past the menu's track on a PS2 boot, whose menu plays one of
the sixteen, decided from the booted platform rather than from whether the menu's loop has
landed), and optionally a saved place still to check. "After" and a saved place both need
the booted listing, so the worker resolves them; the frame thread never needs a listing.
Every worker waits for a background survey before it reads (`MusicDiscs::wait_surveyed`).

**A race's song is parked, not started, when it lands.** A title whose original starts the
song at the green light (`oag_title::Music::race_song_start`, every title) has the hand-off arm
`Audio::hold_race_song` first; a track that lands while it is armed waits decoded in `Audio` and
`Audio::race_tick` starts it on the first step the race is no longer gated. Starting is a voice on
a decoded `Arc<Sound>`, so no worker runs at the green light. See
[the now-playing page](../formats/now-playing.md#when-the-song-starts).

**`--dump-audio` waits.** A dump is compared sample for sample at a tick count, so with a
dump every music start blocks until its worker lands (`Audio::settle_music`). Waiting does
no music work on the calling thread; it only blocks it. The browser never waits: its page
thread polls.

**The song that ends is freed elsewhere** (2026-12-25). Freeing a song is one `munmap` of its samples: 4.9 ms
for 29.0 MiB (158 s of 48 kHz stereo) under `strace`, on whichever thread lets go last. At a song's natural end that is
the frame thread, when the next track replaces `Audio`'s `race_cache`; a song stopped part-way is held by its voice
through the release, so the mixer's render lets go last, with the mixer lock held (read from the code, not measured).
A `Sound` of 1 MiB or more now hands its samples to `oag_thread::background()` (`mixer/free.rs`).
`OAG_RENDER_BENCH_RACE`, soundtrack on, the tick the first song ends in: 5.4 ms before, 0.86 and 0.92 ms with the free
on another thread, against a median of 0.6 ms.

The worker gives the samples back 256 KiB at a time. One `munmap` of 29 MiB stalled a second thread's own map calls
by 3.7 to 6.1 ms while the kernel released the pages; in steps the longest stall was 0.13 to 0.29 ms (three runs each).
Android frees the song whole on the worker: its allocator answers each shrink with a new block and a copy, 660 ms of
copying for 29 MiB on a Galaxy S21 against 2 ms for one free (four rounds, 2026-12-27).

**A song change starts no thread** (2026-12-26). A thread start is code that runs once in minutes, and a page of it
the kernel no longer holds is read from the drive, which may be asleep ([program-pages.md](program-pages.md)).
`oag_thread::background()` is one thread started with the race's music (`Audio::start_race_music`). By a channel it takes
the free of the song that ended, the fetch ahead of the next one, and the fetch at a boundary the prefetch did not
cover. A race's launch fetch, a skip and a `MUSIC SOURCE` switch keep a thread of their own: somebody waits for
them. The worker runs one job at a time, so a boundary fetch behind a stale prefetch waits for it to end.
Two things still start threads in a race: the save of the soundtrack's place every 10 s (`oag_game::music_state`), and a
decoder that shares one song out over `oag_thread::par_map` (Omega's stems), which does so from the worker and not from
the frame. `oag_thread::threads_started()` counts every thread the crate starts;
`tests::race_song::a_song_change_in_a_race_starts_no_thread` holds it still from a song's start to the free of it.

## Granular reads

A listing needs each track's length, which sits in the entry's head: a RIFF header
(ATRAC3+, ATRAC9) in the first hundred bytes, an MP3's `Info` frame in its first frame.
`oag_music::measure` reads `MEDIA_HEADER_PEEK` (64 KiB) through `Archives::peek_name`,
which on a PSARC inflates only the leading block (`psarc::Directory::read_entry_head`) and
on a WAD reads a stored or LZSS prefix (`Archive::peek`). A head that does not say falls
back to the whole entry. HD's listing used to inflate all fifteen tracks (about 75 MiB).
Omega's plan reads a loose stem's header for its channel count instead of the whole stem.
Only the track that will play is decoded, one per fetch. One at a time is the rule, not a
guarantee: a prefetch that a `MUSIC SOURCE` switch drops keeps decoding on its detached
thread beside the switch's own fetch, and its result is thrown away.

`hd_music_ground_truth.rs` and `vita_2048_music_ground_truth.rs` assert, on every track,
that the head-read length equals the whole entry's, to the bit.

## The probe

`oag_sound::probe` counts every listing, track decode, front-end decode, mix-table read
and survey on the thread that ran it. `oag-game` marks its frame thread, where each is
logged at warn with its duration (`audio: <what> on the frame thread took N ms`); on a
worker it is a debug line naming the thread. The 40 ms frame warning cannot stand in for
it: a frame the session marks as a load stall is never logged, and both HD's menu-music
start and the launch frame were such frames.

`crates/game/tests/music_resume_ground_truth.rs` (`just test-data`) asserts the probe does
not move on the calling thread across the survey, the menu music, a race start, its first
tick, a resume from the menus, a saved place, a track change and (on both Pulse discs) a
`MUSIC SOURCE` switch, on all six titles. Putting one synchronous listing read back into
`start_race_music` fails it on HD and on Pulse PS2.

## Measured on the Steam Deck (2026-10-19)

Steam Deck LCD, gamescope 1280x800 at 90 Hz, vsync, windowed `:1` with Steam's
environment over ssh, `--frame-log`, release build with `-C target-cpu=znver2` in the
AppImage container, AC power, Deck load average 0.8 to 1.3. "Before" is main at
`6a792d50d` plus the probe alone. Times are what the probe logged; "frame thread" is work
that blocked a frame (or the window's start, for `--race`).

| Case | Before: on the frame thread | After: on the frame thread | After: on the worker | Frames over 40 ms (worst), before / after |
| --- | --- | --- | --- | --- |
| HD front-end music start | 231 ms (13 mix tables + 218 MP3 decode) | 0 | 14 + 216 ms | 0 / 0 (a stalled frame hid it) |
| HD menu-launched race with a saved place (`--measure-race-load 2`) | 305 ms listing; worst main-thread frame 328.3 ms, `launch_race` span 325.1 ms | 0; worst frame 21.1 to 22.2 ms, span 16.8 to 17.2 ms | listing 24 ms, track 598 to 603 ms | 0 / 0 (a stalled frame hid it) |
| HD `--race` | 224 to 308 ms listing + 293 to 416 ms track, before the first frame | 0 | listing 23 ms, track 425 to 431 ms | 1 (41.7 to 45.7) per run over 4 runs / 1 or 2 (43.0 to 49.8) over 4 runs |
| HD track change (saved place at 218 of 227.5 s, real audio) | 0 at the change (the prefetch was in) | 0 | next track 437 to 441 ms | 0 or 1 (42.6) / 0 or 1 (41.9) |
| Pulse PSP front-end music start | 94 ms | 0 | 109 ms | 1 (96.7) / 0 and 0 |
| Pulse PSP `--race` | 670 to 687 ms track decode, before the first frame | 0 | 702 to 706 ms | 0 / 0 |
| Pulse PSP survey (boot, or a launcher pick's load frame) | 359 to 366 ms on `main` | 0 | 359 to 364 ms; HD's 19 ms | not separable from the load |

The 40 ms frame warning cannot show most of this: the blocked frames were either before
the first window frame (`--race`) or marked as load stalls. What it does count, the first
race frames, did not move: over nine `--race --autopilot` runs of 18 to 25 s each, base
logged one or two frames of 41.7 to 45.7 ms per run and the fix one or two of 41.4 to
50.0 ms (uploads and first passes, not music), steady 90 fps on both.

**Measured and dropped:** starting the next-track prefetch five seconds into a track
rather than on its first tick, in case two decodes beside the first race frames cost a
second slow frame. With real audio (so the music clock moves) base, fix and the variant
logged 1/2/1, 1/1/1 and 1/1/1 slow frames over three runs each: noise, so the prefetch
still starts at once.

Commands (Deck side; `run.sh` sets private `XDG_*` directories and Steam's environment):
`./run.sh <label> 25 hdfury-ps3-eu-dec.iso --race --autopilot`,
`./run.sh <label> 75 hdfury-ps3-eu-dec.iso --measure-race-load 2` with a `music.toml`
place for `Wipeout HD`, `./run.sh <label> 45 <image>` for the front end, all with
`RUST_LOG=info,oag_sound=debug`; `--no-audio` except the track change, where the music
clock has to move.

## Not moved

- **Opening the booted source to identify it** for a launcher pick now runs on the
  survey worker too, but the launcher's load itself (archives, front end) still opens the
  same source on the frame thread inside one stalled frame. That is the load's, not the
  music's.
## Landed 2026-11-02

- **A menu-launched race on a track already in `race_cache`** spawns no `MusicFetchWorker`
  and decodes nothing: `Audio::race_music_fetch` returns `None`. Ground truth
  (`music_resume_ground_truth.rs`, `*_second_launch_decodes_nothing`, Pulse PSP and HD):
  the first launch is a fetch, the second is none and its hand-off does no music work on
  the calling thread. The Deck count of `read and decode on race-music` lines is not
  re-measured (the Deck was not offered).
- **Omega's music bank is read and parsed once per run.** `Listings` keeps an
  `oag_music::omega::Prepared` (the playlist and the bank's bytes) beside the listings;
  `load_entry` takes it from there, and `mix_with` reads an embedded stem out of the kept
  bytes. Ground truth: `omega_reads_its_music_bank_once_across_tracks` (two tracks,
  `MusicDiscs::bank_reads() == 1`). 2048 and HD carry `state_tracks: None` and list their
  tracks by name (`declared_names`, a directory read, no bank): **checked, differs**.

## The music pool (landed 2026-11-02)

OPTIONS > AUDIO > MUSIC lists every soundtrack source this machine can open, each on or off:
the booted disc (on by default), each other title's disc image found on the search path (one
row per title and platform, off; the first image found stands for it) and each folder under `[audio] music_folders` in `settings.toml` (off
unless its `enabled` is set). Switches persist per title (below), keyed by a stable source id
(`disc:<title slug>:<platform>`, `folder:<path>`); an id absent from the table takes the
default. The page has one on/off row per source (label left, ON or OFF right, the image's or folder's
full path under the selected row), made from one template row in `menu.toml` by
`Definition::expand_rows`, so pad, mouse and touch work as on every other choice row. With
fewer than two sources the page and the MUSIC row that opens it are left out.
Adding a folder from the menu needs a text input widget and is open.

**Kept per title.** Each title has a `[music_profiles."<Title::name>"]` table holding
`music_source` (the `MUSIC SOURCE` row) and `music_switches` (this page), so what is chosen
while playing one title changes no other. Both pressings of a title share it: `MUSIC SOURCE`
is itself the choice between them. The folder list (`music_folders`), `music_order` and the
volumes stay in `[audio]`, one value for every title. A file with the old `[audio]
music_source` or `music_switches` has them copied into every title's table on load, a title's
own value winning, and the old keys are dropped
(`oag_game::settings`'s `music_profile` module). The pool is given every title's switches and
applies the booted title's once the survey has named it (`Pool::configure`).

**What a race plays.** The playlist is one numbered list: the booted soundtrack in its own
order first (when the booted disc is on), then every other enabled source's songs, discs
before folders, discs in id order, a folder's files in path order. A song is `Loaded::from =
None`, the same as the PSP front end's loop, so `MUSIC SOURCE` never moves it. With only the
booted disc on the list is the booted soundtrack, `playlist_len` equals its length, and every
`RacePick` resolves as before (`tests::pool::with_only_the_booted_disc_on_the_playlist_is_the_booted_soundtrack`).
The booted title's other pressing is not a row: choosing between the two encodes of one
soundtrack stays the `MUSIC SOURCE` row's job and keeps its seek-across-encodes behaviour. A
different title found on two images of one platform (HD's encrypted and decrypted image, Pure EU
and USA) is one row, from the first image found; a title on two platforms is two rows
(`WIPEOUT X (PSP)`, `WIPEOUT X (PS2)`) and contributes its songs once, from the first enabled
row in id order, so no song plays from two encodes.

**The song's name.** It is decided on the fetch worker and arrives on `Loaded`, so the frame thread
never reads a listing for it: `fetch_track` names the song at the position `locate` matched in the
played pressing's own listing, `fetch_extra` at the position its `Extra::Disc` carries (or from a
folder file's tags), and the caches (`race_cache`, the parked track) carry it beside the sound.
`Audio::now_playing` returns what was stored when the voice started or swapped
(`docs/formats/now-playing.md`, "Names", for the fallback ladder and the record rule).

**Music order.** `[audio] music_order` is `sequential` (default, as the disc's `Music Order` list
defaults) or `random`, one row, `MUSIC ORDER`, on the AUDIO page for every title. It is not on the MUSIC
page, which is left out of the tree with a single source. Sequential is the numbered list above. Random
plays a deck (`oag_sound::shuffle::Shuffle`): every song once in a shuffled order, then a fresh shuffle
that never opens on the song that just ended, so no song repeats before all have played. Next and
previous walk it; previous goes back through what played (and starts the song over when nothing earlier
is remembered), and going forward replays that trail before the deck is touched again. The deck follows
the playlist as it changes: a scan that lands adds its songs to the round at random places, a source
switched off drops its songs. The first song of a run under Random is drawn from the whole playlist on
the fetch worker (the length is not known earlier), never the PS2 menu's own track. A saved place from
`music.toml` is the song just played and the rest of the round is every other song. The fetch ahead is
the deck's `peek_next`, so the boundary reuses it as before.

The shuffle is presentation randomness: it has its own `oag_core::Rng`, seeded by the host from the
clock (`Audio::seed_music_shuffle`; tests use the fixed default), and nothing in `World`, the state hash
or the race's `Rng` touches it. It orders the race playlist only: a menu plays its authored loop (the
PSP's `frontend1.at3`, HD's mix, the PS2's track 0), which is not a playlist, so the setting does not
change menu music. Applies from the next song on; the song playing goes on.

**Menus.** The front end's music is unchanged: it is the disc's authored loop (the PSP's
`frontend1.at3`, HD's mix tables, the PS2's track 0), and the pool does not replace authored
data. The pool feeds the race playlist only.

**Never on the frame thread.** The disc scan and each folder scan are their own workers, so a
hung mount cannot delay the booted disc's survey or its music (`wait_surveyed` gates only the
survey). A scan with no answer after 20 s reads `SLOW OR NO ANSWER`, and moves to its count if
it answers later; its thread is detached, never joined, so it cannot hold the menus or the
process's exit. A race whose booted disc is off waits up to 8 s on its own worker for a scan
still running, then plays what is listed. A song that will not read or decode (a mount that
went away) is logged and passed over for the next one, up to four, so the song playing and the
rest of the playlist are untouched. A folder plays `.mp3`, `.flac`, `.ogg`/`.oga` (Vorbis) and `.opus`
(`oag_music::file::EXTENSIONS`), decoded in process on every target. `symphonia` 0.6 reads MP3, FLAC,
Vorbis and the Ogg container (MPL-2.0); it has no Opus decoder, so Opus packets come out of its Ogg
reader and into `opus-rs` (BSD-3-Clause, pure Rust, no C, builds for wasm, Android, Windows and macOS).
`opus-decoder` (MIT/Apache) was tried first and panics on a plain 20 ms stereo CELT packet in a debug
build (a `u8` shift overflow in its anti-collapse mask), so it was dropped. The Opus path applies the
stream's pre-skip and the Ogg reader's end trim; a half-second fixture decodes to exactly 24,000
frames, about 26-31 dB SNR against libopus (lossy 24 kbit/s). Opus with more than two channels is
refused by name. WAV is not read.

**The folder cache.** `folders::Disk` keeps, per walked folder, each directory's modification
time with its songs and subfolders in `<audio cache dir>/music-folder-<hash>.tsv`; a later walk
stats a directory and reuses its entry when the time is unchanged, and lists only the
directories that moved (a change below a directory moves only that directory's time).

Measured on the host's two NFS shares (2026-11-02, `Disk::list` called directly, a cold walk
then a cached one; hidden entries and a NAS's `@eaDir` metadata folders are skipped, which is
why the counts are the songs and not the `find` count that includes one folder named after every
song):

| Share | Songs | Cold walk | Cached walk | Remembered listing usable after |
| --- | --- | --- | --- | --- |
| Beatport | 3,328 | 30.5 s | 0.31 s | 12 ms |
| Music | 16,199 | 49.6 s | 7.0 s | 117 ms |

`FolderScan::start` returns in under 100 microseconds in every case, a share that does not
exist fails in 20 ms, and a scan with no answer after 20 s reads `SLOW OR NO ANSWER` until it
answers. From the second run on, the previous run's listing is offered as the folder's songs at
once (`Reader::remembered`, read from the cache file on the worker) while the walk checks it,
and a walk that then fails keeps that listing: a race with the booted disc off does not wait
for a slow mount it has already listed.

## No streaming or progressive decode

**Decision (2026-09-03): a track is decoded whole on a worker thread. Do not
build progressive decode without a stated handheld memory budget to measure
against.** No load hitch needs it: each was solved by moving the decode off the
frame and callback threads with the buffer kept whole.

Why a ring would cost a feature:

- It saves no peak memory unless bounded well below a track, and a bounded ring
  cannot seek past its horizon. `race_position`, pause and resume, and
  `set_race_music_source` rest on the current free seek. Seek would have to
  re-decode from a checkpoint.
- `oag_audio::mixer::Sound` is shared by SFX, movie audio, menu music and the
  WAV dump, so this changes the real-time core, not the race path.
- The movie `Feed`/`Ring` pattern (a `Mutex` and `Condvar` ring) does not
  transfer: its consumer is the render thread, audio's is the `cpal` callback,
  which must not lock or allocate.

Measured cost of one whole track (longest on each disc, the path the race music
worker uses):

| Disc | Track | `Sound` buffer | RSS delta |
| --- | --- | --- | --- |
| Pure PSP (USA/EU) | 326.1 s | 54.87 MiB | +51 to +55 MiB |
| HD/Fury PS3 | 325.1 s | 59.52 MiB | +48.49 MiB |
| Pulse PS2 ([ps2-audio.md](../formats/ps2-audio.md)) | 204.3 s | 34.37 MiB | not measured |

Two tracks are live at once (the prefetch window), so the peak is about
120 MiB. That is small on a desktop and an open question on a handheld with no
chosen budget. If streaming is built later, decide seek first: fill
progressively and keep seek (no memory gain), or drop to checkpoint seek.
