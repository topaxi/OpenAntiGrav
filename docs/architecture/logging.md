# Logging

What a launch prints, which level a message belongs at, and how to get the rest
back. The sink is `env_logger` over the `log` facade, installed by the binaries
alone (`oag-game`, `oag-view`, `oag-trace`), all through `oag-log`; a library only calls the macros. The
simulation crates log nothing - see the diagnostics note in the workspace
`Cargo.toml`.

## The default

`warn` globally, our own crates (`oag*`) at `info`, `calloop` at `error`. A
launch to a race prints the disc it found, the renderer it chose, the race it
started and anything degraded or missing, and nothing else. The format is the
level and the message, with no timestamp and no module path. That is the
terminal; the log file below is a second sink with its own filter.

`warn` stays the floor for everything that is not ours, because at `info` the
graphics stack narrates every adapter, shader module and pipeline it builds.
Those lines are not this project's to classify: a Vulkan layer failing to load
on the player's machine, or a validation `PERFORMANCE` warning in a debug build,
arrives through `wgpu` at whatever level the stack chose.

## The log file

Every `oag-game`, `oag-view` and `oag-trace` run also appends to one log file, **in addition to** the
terminal, which is unchanged. It exists because a launcher that swallows stderr
(Steam, a desktop shortcut) leaves nothing to read.

- **Where.** Linux `$XDG_STATE_HOME/oag/logs/oag-game.log` (`~/.local/state/...`
  when unset), macOS `~/Library/Logs/oag/oag-game.log`, Windows the local
  application data directory's `oag\logs\oag-game.log`.
- **Which path.** `--log-file <path>` for one run, else `[log] file = "<path>"`
  in `settings.toml`, else the default. **An empty value at either level
  (`--log-file ''`, `file = ""`) writes no file**; there is no separate toggle.
  The key is absent from a fresh settings file on purpose, so the default keeps
  following `$XDG_STATE_HOME`.
- **What.** Its own filter, default `warn,oag=debug,calloop=error` (the
  terminal's, with our crates at `debug`), replaced by `[log] filter = "..."` in
  `RUST_LOG` syntax. `RUST_LOG` does not touch it. Each line is
  `2026-10-06T12:34:56.789Z LEVEL module::path: message`, UTC, so the text
  sorts; a message over several lines keeps its later lines unstamped.
- **One file, appended.** No per-run file, and no size rotation but for
  `oag-server` (below). Each run begins with a
  `===== oag run start (pid N) =====` line, then the build (debug or release,
  git hash), the source named on the command line or in settings, and the Steam
  variables seen (`SteamDeck`, `SteamAppId`, `SteamGameId`,
  `SteamVirtualGamepadInfo` and whether that file exists), written to the file
  only. At startup entries older than seven days are dropped: the rest is
  written beside the file and renamed over it. A line starting with no stamp
  stays with the entry above it.
- **Never in the frame's way.** A line is formatted and queued to a writer thread
  that does one `write_all` per line on an append handle, so two processes
  appending interleave whole lines. A full queue drops a line and says so in the
  file; a panic is logged at `error` and flushed first.
- **The code.** `crates/log` (`oag-log`); `oag-game` wires it in `main.rs`.
- **`oag-view` and `oag-trace`** call `oag_log::tool::start` right after
  parsing the command line, with their own name for the file
  (`oag-view.log`, `oag-trace.log`, same directory, same seven-day prune, same
  line format) and the terminal defaults they always had (`oag-view`:
  `warn,oag=info,calloop=error`; `oag-trace`: `warn,oag=info`). Their stdout
  reports are untouched. They read no settings file, so the file is `--log-file
  <path>` (empty writes none; the same flag as `oag-game`'s, one shared
  `oag_log::tool::LogArgs`) and the file's filter is the environment variable
  `OAG_LOG_FILE_FILTER` in `RUST_LOG` syntax, else the same default as the
  game's. **Chosen, not measured:** the tools log to a file by default, as the
  chosen default is a file in addition, so a launch under a launcher
  that swallows stderr is not blind. A parse error from clap exits before the
  file opens and leaves no file.

### A server's files are bounded

A lobby stays up for weeks, so the prune at startup is not enough: every
`oag-server` command (`lobby`, `race`, `extract`, the standalone server) calls
`oag_log::tool::start_server`, which holds its file to `rotate::SERVER`
(chosen, 2026-12-24): **8 MiB a file, 3 moved files** (`x.log.1` to `x.log.3`),
so 32 MiB a name. The lobby writes `oag-server-lobby.log`; every race child
appends to the one `oag-server-race.log`; so a server's folder stays at
**64 MiB** or less. The game and the tools keep a single file.

- **What is left out.** The lobby copies its race processes' lines into its
  own file at `debug`, but the once-a-second `tick ... hash` and `health:`
  lines at `trace`: `OAG_LOG_FILE_FILTER=warn,oag=debug,oag_net::online::race_proc=trace`
  brings them back.
- **Several writers.** Race processes of two slots share a file. The rename
  runs under a non-blocking lock on `x.log.lock` and looks at the size again
  inside it, and each writer reopens the path at most a second (or 128 KiB of
  its own lines) later, so a file can pass 8 MiB by the lines written
  meanwhile.
- **Failures.** A rename that fails empties the file instead, so the limit
  holds. A full disk or a lock that cannot be made costs lines, never the
  process: writes are unchecked on the writer thread.
- **`logrotate`** on the folder works with `copytruncate` (writes append) and
  with rename, `create` or not (the path is reopened). Rotate `*.log` only.
- **Not covered:** what a server writes to standard output and error. Under
  systemd that is the journal, which bounds itself; redirected to a file by
  hand, it is the operator's to rotate.
- **Tests:** `oag_log::tests` (two writers on one file, a rename underneath, a
  rename that fails, an oversized file at startup).

## The file's filter takes no lock

The file's filter (`debug` from our crates, `warn` from the rest) lets `log::max_level` through at
`debug`, so every `debug!` in `naga` and `wgpu` reaches `oag_log::Tee` to be refused, from all the
pipeline-compile threads at once. The filter is therefore outside the sink's mutex; only a line
that is written takes it. Behind the mutex the refusals were 10.4 % of a photo-mode test's CPU
samples (lock, futex calls, unlock), 0.7 % after (2026-12-22, `perf record -e cpu-clock:u` on
`photo_mode_ground_truth::native_shot::a_single_frame_shot_does_not_depend_on_the_render_scale_or_the_upscaler`).

## Which level

One question sorts a message: **what does a player lose, or want to know?**

| Level | What it is | Examples |
| --- | --- | --- |
| `error` | Something the player loses. | An asset the race needs failed to load; the device was lost; a save could not be written. |
| `warn` | A degraded but working path. | A fallback is in use, an optional asset is absent, a texture was trimmed to a smaller mip, and every loader line that says something **draws or plays nothing**. |
| `info` | A lifecycle line a user would want to read. | The disc image, the audio device, the renderer, a race starting (`racing on <title>: <circuit>`), the grid, a ghost saved, leaving the race, a pilot saved or deleted, a conversion that explains a wait ("decoding ... once; cached after this"). |
| `debug` | What a load did. | Counts, sizes, timings, loader reports, screen transitions, which language was picked, one line per race-load stage and its summary table ([`load-time.md`](load-time.md#reading-a-load-from-the-log)). |
| `trace` | One line per item. | One line per sound cue, per ship, per frame or tick, per archive entry a load reads (`oag_assets`). |

Three things that are not obvious from the table:

- **A new line starts at `debug`.** `info` needs a reason a player cares. Statistics,
  a subsystem saying it is armed or ready, and anything that repeats during play
  (each race, pause or pickup) stay at `debug` or below.
- **An absence stays at `warn`.** The project rule is to draw nothing and say so
  ("Never invent what the assets already author" in `CLAUDE.md`); hiding that
  statement at `debug` would hide the absence it exists to report. A message
  that is only a count of what *did* load is `debug`, even when it is long.
- **A flag or environment variable the user passed is acknowledged at `info`.**
  `--prefetch` progress, `--autopilot`, `--zone-stage`, the shadow dump from
  `OAG_DUMP_SUN_OCCLUSION`: the user asked, so the answer is theirs to see at
  the default filter. `--trace` raises screen transitions to `info` for the
  same reason. A line that **reports the result of a `--screenshot` or
  `--trace-out` capture** is the same kind of thing (`frame at tick N: ... draw(s)
  submitted`), and `wreck_ground_truth` parses it: leave such a line where it is
  and grep `crates/*/tests` and `scripts/` for its text before moving any.

## Mod lines

A wasm mod writes through `oag_ext::log` (`oag.log`). The race emits those lines only in a
debug build or with `OAG_MOD_LOG=1`; a release build with the variable unset emits nothing.
Each is `mod <id>: <text>` on target `oag_raceplay::mod_log`, at `debug` for `info` and
`debug`, `trace` for `trace`, and `warn`/`error` as written, so a mod never adds an `info`
line a player reads. At most 8 lines a tick, 256 bytes a line and 256 lines a module a race;
the first line dropped adds one `warn` saying so. The simulation path itself logs nothing:
the lines are collected in the host call and written after the tick's calls, and are not in
the state hash (`docs/architecture/wasm-extensions/determinism-and-state.md`, "Log lines").

## Loader reports

The loaders (`race::load`, `boot`, the sound banks, the preview cards) return
their account of themselves as a `Vec<String>`, because a test or a `--dry-run`
reads the same strings. The strings carry no level, so they all go to the log
through `oag_raceplay::loader_log`:

- `loader_log::lines` logs a report at `debug` and each line that says an asset
  is absent or was not used at `warn`.
- `loader_log::lines_at(Level::Trace, ...)` is the same for a report with one
  line per item.
- **A dangling track-audio reference is not an absence.** A circuit's node that names a label no loaded bank carries, or a cue its bank does not spell, is the disc's own authoring: its per-cue line (`node(s) dangle`) is `debug` and the circuit gets one `warn` summary (`N cue(s) the circuit names and its banks do not author`). It only counts as dangling when every bank the circuit tried to load parsed, so a Wwise bank that did not read (Omega) keeps its `warn` lines. `docs/formats/hd-audio.md` has the proof for HD, `2048-audio.md` for 2048.
- **A partial node count is not an absence.** A `.rcsmodel` line such as
  HD Talon's Junction's `track.vex: 70 of 126 mesh node(s) drawn ... 56
  addressed no chunk, 0 had no recoverable vertex stride, plus 904 chunk(s) no
  node references, drawn in world space` stays `debug`: a node that addresses
  no chunk names a hash the file does not carry, so no chunk is lost, and every
  chunk the file does carry is drawn (none without a stride, the rest in the
  world-space pass). Read off a `--race` load of `hdfury-ps3-eu` at
  `RUST_LOG=oag=debug`, 2026-11-02. Treating it as an absence warned for a
  picture that was on screen once already (the speed pads,
  [`pads.md`](../rendering/pads.md)). Only `(0 triangle(s))` is an absence.
- A DLC pack that would not open is one: the race, boot and placeholder paths
  word it through `loader_log::dlc_problem`, whose `(not mounted)` is in
  `ABSENCE`.
- One report gives at most eight absences a `warn` line of their own. The rest go to `debug`
  and one more `warn` line names each of them: 2048 lacks thirty-odd
  particle effects, and thirty near-identical lines bury the three that differ.
  The cap is `WARN_CAP`; nothing is dropped, only moved, and the closing line
  names every absence it holds back.
- What counts as "says an asset is absent" is one list, `ABSENCE` in
  `crates/raceplay/src/loader_log.rs`, with a test over lines taken from real
  reports. A loader that learns a new way to say "this draws nothing" adds its
  phrase there; a phrase missing from the list hides an absence at `debug`,
  which is why the list errs towards `warn`.

Call `loader_log` rather than `info!("{line}")` in a loop. A loop at `info` is
how a launch got to print four hundred lines.

## What stays on stdout

A `println!` is a command's output, not a note about it: `oag-unpack` tables,
`oag-wad` listings, `oag-trace` CSV and summaries, `oag-view` reports, the
`--screenshot` and `--trace-out` result lines, and the key hints the game prints
for a player at the terminal. They are what a user redirects, so `RUST_LOG` does
not touch them. Runtime chatter belongs on the logger.

## The frame-log line

`--frame-log` (or `OAG_FRAME_LOG`) prints one `info` line a second, `key=value` fields split on
spaces (`crates/game/src/devrun.rs`, `format_line`): `stage`, `fps`, `frame_ms`, `p99_ms`,
`cpu_ms`, `gpu_ms` (the scene pass alone), `present_ms`, `target_hz`, `window`, `surface`,
`render`, `governor`, `pass_ms`, `reflection`, and last the four chains timed apart from the scene
pass and the labelled passes: `post_chain_ms` (HD/Fury's post chain: metering and glow, so it reads about 1.9 ms with bloom off), `blur_ms` (the motion blur),
`upscale_ms` and `upscale_presented_ms` (FSR 3's render- and presentation-resolution halves), each
the overlay's mean of the same reading and `-` until it has one (a title or setting that draws no such
chain never has). With them the line carries every GPU timer the game keeps. **New fields are only
ever appended**, because the Android scripts read the earlier ones by name.

`pass_ms` is `-` until a pass has come back, else every separately-encoded pass's mean GPU time over
the last 120 frames, a frame the pass did not run in counting zero (the overlay shows the mean over
only the frames it ran in), in milliseconds as comma-joined `name:ms` pairs in the overlay's row
order, the name lowercased with `_` for a space: `pass_ms=glass:2.97,shadow_map:2.36,self_shadow:1.77,occlusion:4.23,probe_blend:0.15,hd_zoom:0.50,blit:3.61,hud_and_ui:1.42`.
Rows the overlay hides under 0.1 ms are kept here. The rows and what they time are in
[dynamic-resolution.md](../rendering/dynamic-resolution.md), "Every other pass has a row of its own".
`reflection` is the step the glass and sea target is drawn at (`original`, `half` or `quarter`, the
step REFLECTION RESOLUTION `auto` is at), `-` in a race or stage with no such target; the overlay's
`GLASS` row names the same step.

## Getting the rest back

`RUST_LOG` replaces the whole default expression, so name `warn` again unless
you want the third-party crates at their own level.

```sh
RUST_LOG=warn,oag=debug oag-game ...                 # what every load did
RUST_LOG=warn,oag=trace oag-game ...                 # every line there is
RUST_LOG=warn,oag_sound=trace oag-game ...     # one module
RUST_LOG=warn,wgpu_core=info oag-game ...            # the graphics stack as well
RUST_LOG=warn,calloop=warn oag-game ...              # put back the key-repeat noise
RUST_LOG=error oag-game ...                          # only what the player loses
```

The defaults live in `init_logging` in `crates/game/src/app.rs` (which carries
the reasoning for `calloop`), `crates/view/src/logging.rs` and
`crates/trace/src/logging.rs`; the file's is `oag_log::tool::FILE_FILTER`.
