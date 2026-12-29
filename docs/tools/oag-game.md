# `oag-game`

The composition root, and the only binary that is the game rather than a tool for
looking at it. It has two halves, and one leads into the other.

- **The front end**, which is where it boots: `LogoFMV` playing the disc's own
  40-second intro, then the Language
  Selection screen, both driven by the disc's own data. Everything about it is on
  [front-end boot](../architecture/frontend-boot.md).
- **A race**, which is what picking a language starts: a track and a ship loaded off
  the same disc, the simulation stepped at a fixed 60 Hz from the keyboard, drawn
  from behind the ship by the chase camera the ship's own data describes.

`--race` skips the front end and goes straight to the second. It is the same race by
the same route through the same code; what it saves is parsing the menus and
opening the intro.

This page is about the race. Nothing is written anywhere and the disc image is opened
read-only.

## Running it

```sh
just play           # the launcher (a card per title), then intro, menu, a race
just play --race    # EU Pulse, the race on its own
just play --dev --race   # the dev profile: quicker rebuild after an edit, slower game
just play --interpreter --race   # simulation mods on wasmtime's Pulley interpreter, not Cranelift
```

`just play --race --players 4` splits the window into one view per local player
(1 to 8, default 1), the layout and the camera rig chosen rather than measured; see
[split screen](../rendering/split-screen.md). With `N > 1` the keyboard and the first
pad drive slot 0 and each further pad the next slot, in connection order; a pad
plugged in mid-race takes the lowest free slot and one unplugged frees its slot.
From the menus, MULTIPLAYER (one row on every title) leads to a page whose LOCAL MULTIPLAYER row opens a screen where each device
presses a button to take a seat, START begins with the seated count, and
`--menu-page pulse-main`, `pulse-racebox`, `pulse-single` and `pulse-options` draw Pulse's own `Main Menu`, `Racebox`, `Single Player` and `Additional` screens (title, rows, help lines and lists read off `MainMenu_Definition.xml`, `RaceBox_Definition.xml`, `Additional_Definition.xml`) as compare-only stills: the live pages stay `menu.toml`'s ([compare page](compare-page.md#pulse-list-screens-and-the-pause-menu-2026-11-23-pulse-gap-pairs)). `--menu-page join[:N]` draws it as a still with `N` seats taken. LAN opens a page with HOST GAME and JOIN GAME (see [LAN play](../networking/README.md#lan-play-2026-10-14)); `--menu-page lan-lobby[:N]` and `--menu-page lan-join[:N]` draw its lobby with `N` people and its host list with `N` hosts as stills. ONLINE opens the online lobby flow ([online lobby](../networking/online-lobby.md#8-the-online-menus-2026-10-16)); `--menu-page online-room[:N]` (`online-room-raced`, `online-room-fury`: after a race, a FURY Eliminator) and `--menu-page online-list[:N[:K]]` draw its room (`N` people) and its room list (`N` rooms, the second closed, the cursor on row `K`) as stills. On a desktop its START opens the window layout screen (windows, seats per window, cut, monitor, windowed or fullscreen; [multi-window](../rendering/multi-window.md#the-layout-screen)), drawn by `--menu-page window-layout[:PEOPLE[:WINDOWS[:MONITORS[:EDITED]]]]`. Its START opens the seat assignment screen (who sits in which pane, [multi-window](../rendering/multi-window.md#the-seat-assignment-screen)) when there are two or more windows, drawn by `--menu-page seat-assign[:SEATS[:ORDER[:UNCONFIRMED]]]`.

`OAG_RENDER_BENCH_RACE=<path stem>` on a `--race --autopilot --screenshot x.png` run plays the whole race headless and writes a per-frame CPU/GPU/frame-time CSV and a JSON summary instead of a screenshot; `just bench-render` is the matrix over the titles and takes the gate lock - see [render bench](render-bench.md).

WASD steers (arrow keys also work), X or Return thrusts, Q and E are the left
and right airbrakes, C and V are square and triangle.

**F11** toggles the window you press it in between borderless fullscreen (on the monitor that window is on) and windowed; it is per window and not saved. See [multi-window](../rendering/multi-window.md).

**Escape goes back one level**, and only quits when there is nothing behind:
from a race it returns to the menus, from a menu page it pops one page, and from
the root page or a `--race` run - which never had menus - it quits. Backing out
of a race **discards** it; there is no pause and re-entering loads a fresh one.
The whole rule is on the [menus](../architecture/menus.md#what-escape-does) page.

The keys are the same
[abstract button layer](../ghidra/functions/psp-pulse-usa/input.md) the front end uses;
there is one mapping from a keyboard to a snapshot and both halves go through it,
one set of devices for the whole session, so a key held across the handoff stays
held.

**A gamepad works too**, and needs no configuration: left stick or d-pad steers,
R2 or A thrusts, the shoulder buttons are the airbrakes and L2 is both of them.
The whole table, and the two bindings that are interpretations rather than
one-to-one, are in [packaging](packaging.md#gamepad). Keyboard and pad merge into
one button state before any edge is computed, so a press on either is one press.

## Windows: no console window

The Windows build is a window program (`windows_subsystem = "windows"`), so starting it by
double-click opens no black console. Started from a terminal it joins that terminal
(`console::attach_parent`): `oag-game --help` and the other flags print there, redirected
output stays redirected, and because a terminal does not wait for a window program the prompt
comes back before the output. `scripts/check-windows-subsystem.sh` reads the PE header of a
MinGW build to prove the exe is a window program.

## Finding the disc image

The positional argument is optional. Left out, the image is searched for:
`data/images/` under the current directory first, which is what a checkout has,
then beside the program (the AppImage's folder, else the executable's folder,
and an `images/` folder in either), then
`~/.local/share/oag/images/`; `$OAG_IMAGE` short-circuits the lot. The full order
is in [packaging](packaging.md#where-the-disc-image-comes-from), and
`crates/source/src/source.rs` is the code. **No image ships with the engine** and
none ever will - see [legal](../overview/legal.md).

**Finding more than one opens the chooser.** `oag-game` with nothing named reads
every image on the search path and draws one card per title from the title's own
system art ([launcher](../ui/launcher.md)). `just launch`, `--launcher-list` and
`[launcher] style = "list"` show the list instead: every image with what it
turned out to be - the title off its own serial, its platform, and its file name.
Up and down choose, Enter or X boots the one under the cursor, Escape quits.

```
OPENANTIGRAV
SELECT A DISC IMAGE

> WIPEOUT PULSE   PSP UCUS-98712   PULSE-PSP-USA.CHD
  WIPEOUT PURE    PSP UCES-00001   PURE-PSP-EU.CHD
  WILL NOT OPEN   PS3 BCES-00664   HDFURY-PS3-EU.ISO
  WIPEOUT HD      PS3 BCES-00664   HDFURY-PS3-EU-DEC.ISO
```

One image still boots straight in, and nothing named on the command line, in
`$OAG_IMAGE` or in `settings.toml` ever reaches the screen - those are decisions
already taken. `--launcher` shows the chooser for a single image too, and it
**lists the search path and only the search path**: a configured source is not
one of the rows, so the flag is how to reach something other than it rather than
a list of everything reachable. An empty search path is still the ordinary "no
disc image found" error naming every directory tried, never an empty screen.
It needs a window: `--race`, `--dry-run` and `--screenshot` all name their own
source and are refused rather than ignored.

An image that will not open is **listed and marked rather than hidden**. The
case it exists for is a PS3 disc: `hdfury-ps3-eu.iso` and its decrypted twin
carry the same serial - the `PS3_DISC.SFB` that answers it is outside the
encrypted region - so nothing short of opening the archives tells them apart,
and a chooser that filtered on identity would offer the wrong one. The list's row says
why: the encrypted image is refused by name ("This PS3 image is encrypted.
OpenAntiGrav needs a decrypted image or extracted game folder from your own
disc."), logged at `warn`; see [the PS3 disc format](../formats/ps3-disc.md). See `oag_game::launcher`.

```sh
# No display needed: run the simulation for 45 ticks and write one frame.
just play --race --screenshot /tmp/race.png --ticks 45 --hold cross

# Or through the menus, which is the same picture reached the way a player does.
just play --screenshot /tmp/launch.png --until "Launch Game" --press start,cross --ticks 60

# A screen the press itself leaves (2048's TitleScreen: only a press ends the intro movie)
# stays pressed-free once reached, so the remaining ticks settle it.
just play 2048 --screenshot /tmp/title.png --until TitleScreen --press start --press-until-reached --ticks 424
```

A race opens, in a window, with the circuit's own camera animation (Pulse on a PSP disc;
[race-intro.md](../gameplay/race-intro.md)): 25 s on most circuits, ended early by a held
`cross` once its first second has gone. `--no-intro` skips it for a scripted run with no one to
hold the button. A headless `--screenshot` never plays it (the simulation is driven from tick
0), but `--intro-ticks N` photographs tick `N` of it - `--ticks 0 --intro-ticks 600` is ten
seconds in, and the HUD is hidden as it is for the whole flyby.

`--screenshot` renders through the same scene the window draws, so what it captures
is what a player would have seen. `--ticks` advances the simulation first and
`--hold` holds abstract buttons - `cross` for thrust, `left`, `right`, `l`, `r` -
on every one of those ticks, the same spelling both flags have in the front end.

A capture that reaches `Launch Game` follows the handoff: the front end's leg ends
there whatever `--until` says, and what is left of `--ticks` is spent on the race.
Note that `--press` **pulses** its buttons on alternating ticks, because two rising
edges are what it takes to skip the intro and then pick a language - so the same
`--press start,cross` that gets there leaves the throttle on only half of the race's
ticks, and the ship is correspondingly slower than under `--hold cross`.

| Flag | What it does |
| --- | --- |
| `--launcher` | Show the disc chooser even when a source would resolve on its own. Without it the chooser appears only when nothing named a source and the search path holds more than one image. Lists the search path only - a configured source is not a row - and an empty search path is still the not-found error. Refused with `--race`, `--dry-run` and `--screenshot`, which name their own source and open no window. `--drive` can walk it. |
| `--launcher-list` | Show the chooser as a list of every image instead of one card per title, for this run. `[launcher] style = "list"` does the same for every run. See [launcher](../ui/launcher.md). |
| `--launch-title <id>` | Start the installed title with that id (`wipeout-pulse-psp`) without the chooser; what a Steam shortcut runs. An id that names nothing installed is an error listing the ones that do. Not with a source or `--launcher`. [steam.md](steam.md) |
| `--steam-list`, `--steam-add <id>`, `--steam-remove <id>` | List the installed titles' ids and which are in your Steam library, add one as a non-Steam game, or remove its shortcut; then exit. Linux. Steam must be closed. [steam.md](steam.md) |
| `--steam-force` | With `--steam-add` or `--steam-remove`: write even while Steam runs. Steam may overwrite it on exit. [steam.md](steam.md) |
| `--steam-account <number>` | With the `--steam-*` commands: the Steam account (its folder under `userdata`) when several have signed in and none is the most recent. |
| `--movie <entry>` | Which movie to play: a `Data.wad` entry name, or `hash:XXXXXXXX` for one of the reels whose name is not recovered. Defaults to `Data\Movies\Intro.PMF`, which is what the `LogoFMV` screen plays and the only movie the disc's own boot ever opens - see [frontend boot](../architecture/frontend-boot.md#what-the-disc-actually-does-at-boot). |
| `--reel` | Boot `Intro Screen->IntroMovie1` instead of `LogoFMV`: the code-side state with the frame-counted holds at 144, 231 and 260, playing the 260-frame dev/pub reel those counters describe. **Not the boot order** - the disc never enters that state at boot, and the reels carry no Pulse branding. See [the dev/pub reel](../architecture/frontend-boot.md#the-devpub-reel). Implies `--movie hash:b1ba72c3` unless `--movie` is given. |
| `--movie-frames <n>` | Play only the first `n` frames. All of them by default; `--movie-frames 261` is enough for the reel leg. |
| `--loading-step <step>` | With `--loading-screen`, draw the boot's own media phase at a stated load step instead of the `--prefetch` phase: `decoding`, or `race` for the race load. See [what a movie load says](../architecture/frontend-boot.md#what-a-movie-load-says). |
| `--loading-live` | With `--loading-screen` and `--loading-step race`, run a **real** race load of `--track` on a worker, paced at 60 Hz, and draw the bar as it stands at `--ticks`. The only way to see a stage-driven bar (Wipeout HD's) step: `RUST_LOG=info` also prints each stage with its time from the load's start. See [hd-loading.md](../formats/hd-loading.md). |
| `--loading-card <EVENT[:PAGE]>` | With `--loading-screen` on Wipeout 2048: press Launch on that campaign event's card and draw the race load behind its box (the first event counts as passed). See [2048-loading.md](../formats/2048-loading.md), "Looking at it". |
| `--loading-stage <n>` | With `--loading-screen`, the load stage reported to the bar from the first tick, 0 to 4; on 2048 stage 4 turns the card to its mode page. |
| `--loading-draw <n>` | With `--loading-screen`, the seed the feature is drawn with (default 0): the position in the mode's deck of the seed's first number, logged as `draw N shows feature slot S` (the number the original's `Feature type == S` line reports). How a pair matches the original's own random draw; see [screen-layout.md](../formats/screen-layout.md). |
| `--screen <name>` | With `--screenshot`, draw one named screen straight out of the front-end XML and stop, instead of running the sequence. A debugging view of the screens the boot order does not reach. Names are the XML's own; a `Parent->Child` path works too. `Show Logo` is no longer one of them - the boot order enters it now, so `--until "Show Logo"` reaches the same drawing through the sequence. |
| `--race` | Go straight to the race. Checked before the front end loads anything, so it never parses the menus or opens the intro. |
| `--track <name>` | The track's `.vex` entry in `Data.wad`. |
| `--ballisticng-track <name or path>` | **Only in a build with the `ballisticng` feature (none ships).** Race a BallisticNG Workshop track (or an own-format track by name) instead: a `.wtrk` path, or a name matched against the own-format tracks in `$OAG_TRACKS`, `data/tracks`, `tracks/` beside the program and `<data dir>/oag/tracks`, and the BallisticNG tracks found under `$OAG_BALLISTICNG`, `data/ballisticng`, beside the program and `<data dir>/oag/ballisticng` (`tracks/`, or one or two directories down, which is where Steam puts a Workshop item). The own-format ones are RACE REMIX's CUSTOM tracks ([menus.md](../architecture/menus.md#race-remix-custom-tracks)). The source still supplies the ship, rules and physics (Pulse is the host in every measurement). The load report names everything not mapped. See [ballisticng-tracks.md](../formats/ballisticng-tracks.md). |
| `--track-file <manifest>` | Race a track in this project's own format: the path of a `*.track.toml` with its `.glb` beside it ([track-file.md](../formats/track-file.md), ADR-0063). A file whose art borrows from a disc (`track.host`) races with that disc as the track source: given another title's disc, the game makes it a Race Remix itself (track from a disc of the host on this machine, craft from the one given) and refuses by name when there is none; a file that borrows nothing races on any source, and `track.titles` limits whose craft may race it (ADR-0076 decision 13). Host title's ship, rules and physics; a file with an art section draws its meshes, textures (its own or named on the host disc), sky and flare (ADR-0076), and the report names what the format carries nothing for (fog, point lights, emitters, PVS). `--mode zone` races its loop as the Zone circuit with the host's Zone craft, ramp and HUD ([track-file.md](../formats/track-file.md#zone-mode-on-a-track-file)). Conflicts with `--ballisticng-track`. A disc circuit can be written in the format, locally, with `cargo run -p oag-raceplay --example export_track -- <image> <track or -> <out.track.toml>` (never commit the output). |
| `--team <name>` | Which team's `handlingstats.xml` and model to fly. |
| `--class <name>` | `venom`, `flash`, `rapier` or `phantom`. |
| `--skin-template <team>` / `--skin-template-out <png>` | Write a Pulse team's normal paint as a picture to start a skin from, then exit; `<team>-skin.png` in the current folder unless a file is named. See [player skins](../gameplay/player-skins.md#a-starting-picture). |
| `--art` | Draw the track's art meshes instead of its driveable ribbon. |
| `--collision` | Overlay the collision soup - the geometry the physics world is actually made of, the same view [`oag-view --collision`](oag-view.md#collision) draws - on top of whichever track model was chosen above. |
| `--log-every <n>` | Print a telemetry line every `n` ticks. `0` for none. |
| `--size <WxH>` | With `--screenshot`, the image's size. Default `1440x816`. |
| `--trace-out <file.csv>` | Simulation only, no window: write our per-tick state to a CSV in the capture's own columns, for `oag-trace compare` against one from `scripts/psp-trace.py`. Refused together with `--screenshot`. |
| `--input-script <file.inputs>` | With `--screenshot` or `--trace-out`: drive the run from a committed `.inputs` file instead of `--hold`/`--press` - see [the verification protocol](../reverse-engineering/verification-protocol.md). |
| `--dry-run` | Report what was loaded and exit. |
| `--demo` | Start in an all-AI demo race and chain the next when one ends; any input returns to the menu. With `--dry-run` it flies two demos back to back with no window and prints one line each (`--ticks N` shortens them); with `--screenshot` it captures one. See [the attract demo](../ui/attract-demo.md). |
| `--wallpaper` | `--demo` as a wallpaper: input is ignored. On a Wayland compositor with `wlr-layer-shell` (niri, sway, Hyprland) it is the desktop background of every output, a camera each, and SIGINT/SIGTERM end it; elsewhere it is a window (Escape quits, the machine is kept awake), and `--windows N` gives it N windows, a camera each. See [the attract demo](../ui/attract-demo.md#a-desktop-background). |
| `--wallpaper-fps <N>` | The most frames a second a `--wallpaper` draws, whatever VSYNC and FRAME LIMIT say. Default `30`; `unlimited` leaves only the compositor's frame callbacks (layer shell) to pace it. |
| `--probe-pad` | Print every joystick's ids and axis readings, then axis movements and button presses and releases with the value `[controls.music]` takes for them (a button name or `raw:CODE`), until Ctrl-C ([gamepads](gamepads.md)). Opens no window and no audio; refused with `--race`, `--screenshot`, `--dry-run`, `--trace-out`, `--launcher` and `--drive`. See "Music controls in a race". |
| `--drive <steps>` / `--drive-file <file>` | Run our own menus with no window, driven by a script, and exit non-zero when a step times out or a row is not there. See [Driving the menus with no window](#driving-the-menus-with-no-window). |
| `--replay-png <file>` (`--watch`) | Open a screenshot of ours, or a replay file (`.oagr`), in the replay viewer once the main menu is up, with no boot movie or intro screen first: a photo (a screenshot with a `[camera]`) goes on into photo mode on that camera with its HUD row, any other screenshot's race is paused on the tick it was taken at (CROSS plays it from the start), a replay is played from the start. A file that is neither, a screenshot with no stream, is of another title or needs a simulation module this machine lacks is told over the main menu. Dropping the file on the window does the same on the main menu or in an attract demo. Refused with `--race`, `--screenshot`, `--dry-run`, `--from-png` and `--png-info`. See [replays](../ui/replays.md#a-screenshot-opens-the-viewer). |
| `--default-lobby <host:port>`, `--lobby-ca <pem>` | Developer: the lobby the menus' ONLINE row takes for the default one, and one more certificate authority to trust. See [online lobby](../networking/online-lobby.md#the-menus-connect-step). |
| `--original-menu` | With `--screenshot` or `--drive`: leave out what this build adds to the disc's own screens (2048's RACEBOX, REMIX and MULTIPLAYER tiles, those on ADHOC and CROSS-PLAY included, and pad focus; the rows a pause screen takes that its disc does not author: PHOTO MODE, and Pure's OPTIONS), and draw the rows the disc authors that this build has nothing behind (Pulse's GAME MANUAL on a pause screen), so a frame compares against the original's. A player always has them. |
| `--menu-focus-level <0..1>` | With `--menu-page`: where the focused row's colour pulse stands (`0` the unselected ink, `1` the peak); a still rests at `0`. A pair script reads the level off the original's frame. |
| `--boot-notice` | Show the boot notices (an encrypted Pure DLC pack) in a run that skips them: `--drive`, `--script`, `--benchmark`, `--demo` and the like never wait on one. A drive script reads `stage=notice` and presses its buttons. See [menus](../architecture/menus.md#boot-notices). |
| `--state-log <file>` | With `--drive`, write the game's state as one JSON line per change to this file (stderr when absent). |

All of them apply to a race started from the front end as well, since it is the same
race. `--class` in particular is parsed before anything is loaded, so a misspelling
is not discovered forty seconds of intro later.

## Driving the menus with no window

`--screenshot` drives the disc's own front end and then races what the command line says
(above). **Our own menus** - the race box, RACE REMIX, anything a window's `App` runs - are
driven by `--drive`: the real windowed `Session`, on a device with no window, one tick a frame,
told what to do by a script and reporting what it is doing as JSON. A menu launch goes through
the same `launch_race`, loading stage and race build a pad's does; no parallel path exists to
drift. No display is needed and no picture is parsed.

```sh
oag-game data/images/pulse-psp-eu.chd --no-audio --no-intro \
  --state-log state.jsonl --drive '
    boot                                  # tap Start and Cross through the disc front end
    select racebox; press cross; until page=race
    set race.mode=speed_lap
    select launch_race; press cross
    until screen=picker; select 03_Track; press cross
    until screen.id=ship-select; select Feisar; press cross
    until stage=race within 3000
    screenshot race.png'
```

`--drive "<steps>"` or `--drive-file <file>` (`#` starts a comment); steps are separated by
newlines or `;`, and a word with spaces is quoted (`select "TRACK TITLE"`). `--state-log <file>`
sends the state lines to a file, stderr otherwise. `--drive` needs one disc image (`--source`, or one on the search path), or `--launcher` to script the chooser itself ([launcher](../ui/launcher.md#scripting-and-tests)), and refuses `--race`, `--screenshot` and `--dry-run`. Run it with a profile of its own
(`XDG_CONFIG_HOME` and friends): the menus save settings as a window does.

`OAG_NO_AUDIO=1` in the environment runs the game as on a machine with no sound device, and so does
any game a nextest run starts.

**A run that looks at the picture and has nobody to hear it** passes `--no-audio` (a null output)
and, beside it, two switches that stop the work behind the sound: `--no-soundtrack` reads and
decodes no music (the front end's loop and the race songs; a PS2 song is 35 MiB of PCM off the
CHD, an Omega one an ATRAC9 decode) and skips the scan of the other discs and folders the MUSIC
page lists; `--no-effects` reads no sound bank for a race (no effect, engine or voice cue, no
announcer, no countdown, and none of their load report lines). Sound effects, speech and movie
sound otherwise go on. A test that reads now-playing, the MUSIC page or an `sfx:` report line
leaves its switch off. Both are restart-safe arguments (`restartable_args`). The same switch on
`oag_raceplay::Options` is `no_effects`, and on `oag_sound::Audio` `set_soundtrack`.

`OAG_NO_READ_AHEAD=1` stops the menus reading the confirmed circuit's bytes while Ship Select is up
([load time](../architecture/load-time.md), "Tenth round"), for a run that measures the difference
or compares what a race loads with and without it.

A drive counts ticks, but a step that waits (`until`, `select` on a row not there yet, a page
transition) spends a number of them that depends on how fast the machine ran. The menus'
backdrop (the movie and the Fury cloud's clip) does not advance on those waiting frames, so
its picture at a `screenshot` depends on the ticks the script counted (`ticks N`, `press`) and
not on how loaded the machine was. Without this, two shots of the HD ship select 241 ticks
apart showed different embers under load, and the hull edges measured against the first moved
by 0.04 of the width against a 0.01 tolerance.

| Step | Does |
| --- | --- |
| `boot` | Tap Start and Cross in turn while the disc's own front end is up (logo, language list) until our menus open, or a race starts of its own (a title with no menus of ours, 2048's front end, goes on into its first event). Those screens are the disc's and have no rows to select. |
| `until <key=value ...> [within N]` | Wait until every condition holds. Each waiting frame is held to one tick of real time (worker threads answer on the wall clock), except on a running race when every key is one the race's own ticks settle (`stage`, `sim_tick`, `race_seed`, `humans`, `count`, and `endrace` until an end screen is up; the end screens are built on a worker): those frames run as fast as the simulation. `ticks N` is never paced; a wait on another key (`background_reads`, `pipelines_ahead` (`busy` while the menus compile a race's shaders, else `idle`), `replay`, `photo_job`, a menu's) still is, so such a wait costs a tick of real time per tick it spends, where a `ticks N` costs milliseconds. Measured on a Pulse race (quick build): `until sim_tick=3000` 57-60 s before, 7-12 s after (load 38-55). |
| `expect <key=value ...>` | Fail now unless every condition holds. |
| `select <row> [within N]` | Move focus to a row by pressing buttons, never by setting it. A row not on the screen yet is waited for until the budget is gone (a scan may add it). `<row>` is a row `id`, a setting key (`race.mode`), an action name (`launch_race`, `quit`: the same in every language), a label (case-insensitive) or `#index`; on a picker, an entry id (`03_Track`, `Feisar`). |
| `set <setting>=<value> [within N]` | `select` the row of that setting, then step it right until it reads the value (its stored value, its label, or for a file the file name). An option the row lists but marks unusable (the custom-track check is still running) is waited for, then the step times out naming why. |
| `config <setting>=<value>` | Apply a setting now, as a changed menu row does (`Session::apply_setting`, which also writes it back), from any screen: in a picker, a prompt or a race's pause menu, where `set` has no row to turn. One launch can run a check under each of `controls.menu_back`'s choices instead of one launch per choice. Only `controls.menu_back` (`original`, `circle`, `triangle`), `graphics.perf_overlay` (`off`, `fps`, `pacing`, `dev`), `stereo.mode` (`on`, `off`) and `graphics.scenery_sort` (`original`, `depth`; a race scene builds its foliage pipelines when it switches to `depth`) are taken: a setting that waits for the next race, for a restart or for a window is refused when the script is read, naming the ones it takes, so a script cannot pass having changed nothing. An open page's row is re-seeded. |
| `press <button> ...` | Tap each in turn: held one tick, released the next. Waits out a page transition first. |
| `press <button>@<seat> ...` | The same tap from the placeholder keyboard of that seat (1 up), the device a `--preseat` seat other than the first holds: a shared screen two people drive (Pulse PS2's Ship Select) reads each seat's own. Seat 0 is the keyboard, so it takes a plain `press`. All words of one `press` are one form. |
| `hold <button> ... N` | Hold every named button down together for N ticks, then let go: `hold left 60` turns photo mode's camera, `hold select up 30` zooms it. |
| `rstick <x> <y> N`, `lstick <x> <y> N` | A pad that is not there: its right (or left) stick held at `x y` (`-1` to `1`, up positive) for N ticks, then let go. The right stick is view-side only (photo mode zooms and tilts with it, the viewer jogs); the left is the snapshot stick, as a real pad's. |
| `pull <l2\|r2> <amount> N` | A trigger pulled `amount` (`0` to `1`) for N ticks. It raises its shoulder's (or, under `thrust_brake`, CROSS's) button in the race's snapshot as a real trigger does, and the replay viewer and photo mode read it apart from the buttons: L2 and R2 scrub, a full R2 is PLAY in photo mode. |
| `back` | The Android system Back (`Session::back`): escape that never quits, except that it abandons an in-game benchmark, which ends a run started on the command line. |
| `away` | The window lost focus (alt-tab): pauses a running race where `pause_on_focus_loss` says to, and never an in-game benchmark. |
| `key` | A key no button is bound to went down (what the attract demo counts as somebody being there). |
| `shortcut down\|up <button>` | A pad button by its own name (`RightThumb`, `Select`, `raw:CODE`) goes down or comes up for the 3D BUTTON row and its shortcut alone ([menus](../architecture/menus.md#3d-button)): the game does not hear it. |
| `type <text>` | Type the word on the keyboard into the prompt that is open, a frame after each letter. Fails when no prompt takes the key. |
| `wreck [slot]` | Destroys the craft in a grid slot (the player's `0` by default) the way `--force-wreck` does to a capture: the destroyed sequence and everything keyed on it then run as in a race. Fails off `stage=race`. |
| `mouse <x> <y>`, `mouse-rel <dx> <dy>` | The mouse moved to a window pixel, or by a distance from where it last was (a drag in progress is observed mid-way). |
| `click [left\|right\|middle]` | A mouse button went down and up; the left unless named. In photo mode and the replay viewer's free lens the click lands on release, so a drag never clicks. |
| `mbutton <left\|right\|middle> <down\|up>` | A mouse button went down, or up, on its own. |
| `wheel [ctrl\|shift] <detents>` | The wheel turned, positive toward the player; `ctrl` and `shift` held where named (photo mode's zoom and roll). |
| `drag [left\|right\|middle] <dx> <dy>` | A button held at the pointer, moved this far in window pixels in steps and released. |
| `fxrow <name>` | The pointer moved to the centre of a named EFFECTS panel row (`exposure`, `saturation`, `speed_blur`, `depth`, `aperture`, `focus`, `rewind`, `play`, `motion_blur`, `shutter`); fails unless photo mode's panel is up. |
| `ticks N` | Let N ticks pass. |
| `wait N` | Let N milliseconds of wall time pass, drawing frames at the pace a waiting step does: a dwell on a screen, which a tick count (unpaced here) is not. |
| `frames <fraction>` | From here each frame is this fraction of a tick (above 0, at most 1; `frames 1` is whole ticks again), so a `screenshot` lands between two 60 Hz steps as a display faster than 60 Hz draws it: the craft turn and the campaign's cards are blended there, and the simulation steps a tick every `1/fraction` frames. A button tap or hold is counted in frames, so navigate in whole ticks and set it for the shots. |
| `drop <path>` | A file dropped on the window: what the window's own drop event calls. A screenshot of ours on the main menu or in an attract demo opens in the replay viewer; anywhere else it is ignored. |
| `draw` | Draw the next frame (nothing is written). Hints on screen are collected from drawn frames only, so a script `draw`s before it reads `hints`. |
| `click hint <button\|escape>` | Click the key or button hint on screen that presses this button, or `escape` (the disc chooser's `ESC QUIT`): a `draw`, then a click on the middle of its rectangle. Fails when no such hint is on screen. |
| `screenshot <path>` | Draw the next frame offscreen through the window's own draw and write a PNG. A selection screen's preview is read off the disc on a worker, in wall time a headless run's ticks can outrun, so the mesh may still be the previous entry's: `until screen.preview=<id>` first. |
| `medal EVENT TIER` | Write a campaign medal (`gold`, `silver` or `bronze`) into the profile under an event's stored name (`tournament/Championship/Venom`), so a script can meet a gate without flying the laps behind it. |
| `lose-device` | Destroy the GPU device, as a driver reset would. The run ends with an error naming the loss, after the session saved what it could ([device loss](../architecture/device-loss.md)); the `--script` flag takes the same entry as `SECONDS:lose-device`. |
| `quit` | End the run. Reaching the end of the script does too. |

Conditions are `key=value`, `key!=value` or `key>=number` (a number at least that large: a wait on `sim_tick` in a networked race needs it, because a client that falls behind steps several ticks in one frame and can step past the exact one), case-insensitive: `stage` (`launcher`, `loading`,
`frontend`, `menu`, `race`), `frontend` (the disc's state name), `page` (the menu page, under
whatever is open over it; `launcher-cards` or `launcher-list` on `stage=launcher`), `screen` (`page`, `picker`, `campaign`, `prompt`, `launcher`, ...), `screen.id`
(the page id, or `track-select`/`ship-select`; on a `prompt`, what it is for: `rejoinrace` for the online REJOIN RACE offer, `hostnotice` for HOST GAME's address notice, `online` for a lobby question), `screen.help` (`open` or `closed`, on a selection screen that authors a Help), `screen.preview` (the entry whose preview mesh a selection screen is drawing, `none` while it draws none) and `screen.partner_preview` (the same for the second half of the shared two-person ship page), `title`, `focus` (the focused row's id, setting
or label - any of them holds), `opening_reads` (`landed` once what the next selection screen
opens on is read, else `reading`; `stage=menu` only), `photo` (photo mode's lens, `internal`, `close`, `track` or `free`, or `none`, on `stage=race`), `loading_threads` (how many threads the `dev` overlay lists as loading, never printed on a state line), `demo` (`loading` while an attract demo's race loads, `running` once it is live), `tournament` (the Tournament in progress as `leg/legs`, `1/3`, on any stage; absent outside one), `benchmark` (`loading`, `running` or `stats` for the in-game benchmark), `race_load` (`reading`, then `built` once the loading screen holds its race; `stage=loading` only), `root` (the root page of the menu tree on screen, `main`, or `pause` over a held race; `stage=menu` only), `rows` (the label, id and action of every row on screen: `rows!=photo_mode` asserts a row is absent), `sim_tick` (the world's tick, on `stage=race`; the flyby holds it at 0), `race_seed` (the seed the race's generator started from, on `stage=race`), `humans` (slots a person flies, on `stage=race`: `0` in a demo), `replay` (the replay viewer while a recording is watched on `stage=race`: `opening`, `playing`, `paused`, `ended` or `stopped`, the last when the build stops matching the recording) `replay_at` (`at/length/built` in ticks, `-` before the first keyframe), `replay_follow` (the grid slot the viewer's picture follows) and `replay_hud` (`on` or `off`), `ghost_row` (the name on the ghost row the last HUD draw was given, on `stage=race`; absent with no ghost), `hud_preview` (the `hud` settings page's live HUD: `up` while the menu stands aside, `ready` once the HUD is read and the menu is in place, absent with no preview), `hints` (the buttons the hints on the last drawn frame press, comma-separated, absent while none is up), `cursor` (`hidden` while a mouse drag is under way, `shown` where the stage would paint a cursor, `none` where none means anything), `notice` (the text of the band over the screen that says why a dropped screenshot did not open, while it is up), `photo_fx` (photo mode's picture controls, the rewind row's tick, `orbit`, `pan`, `fov`, `subject`, `hud` and `free`, the free lens's eye relative to the craft and its yaw, pitch and roll) and `photo_job` (`drawn/frames` of a photo shot of several frames under way, else `none`; a drive draws only the frames it is asked for, and asks for one each frame while such a shot runs), `glass_target` (`WxH` of the glass and sea target on `stage=race`, on a circuit that draws one: the original's size while a photo shot is drawn, the profile's `reflection_resolution` fraction otherwise), `endrace` (`photo` while `Race End Photo` is up, `other` for the rest of the end screens), `endrace_headline` (the results table's headline, `position(1)` or `noposition` for "Ship destroyed") and `race.title|track|track_file|team|variant|mode|source|craft_source|target` (only once a race is loading; `target` is the Eliminator's kills or points to win, on `stage=race` in that mode). On `stage=race` the state lines also carry `hash` (the race's state hash) and `sim_tick`, so a line is written for every tick the race steps and none while it stands still (photo mode, the pause menu).

**The race seed.** A race started from the menus draws its seed from the clock, so one script flies
a different race each run. A test that asserts how a race goes sets `OAG_TEST_RACE_SEED=<n>`
(debug builds), which leaves the race official; `--seed <n>` makes it unofficial, so it records
nothing. The environment variable does not reach `--demo --dry-run` or `--wallpaper --screenshot`,
which take `--seed`, and an online race runs on its lobby's seed
(`oag-server lobby --seed <n>` fixes it, for a race a player hosts too). The state key `race_seed` says
which seed a race got (`crates/game/tests/support/front_end_seed.rs` asserts it).

**What the game reports.** One JSON line whenever anything but the tick changed. A menu state:

```json
{"tick":66,"stage":"menu","page":"race","screen":{"kind":"picker","id":"track-select",
 "focus":{"index":0,"id":"16_Track","label":"Talon's Junction White"},"step":["down","up"],
 "rows":[{"index":0,"id":"16_Track","label":"Talon's Junction White","kind":"entry","enabled":true}, ...]}}
{"tick":64,"stage":"menu","page":"race","screen":{"kind":"page","id":"race","title":"RACE",
 "focus":{"index":5,"label":"START"},"rows":[ ...,
 {"index":5,"label":"START","kind":"action","action":"launch_race","enabled":true}, ...]}}
```

A choice row carries `setting`, `value` and `values` (`value`, `label`, `unavailable` when the
menu offers it but cannot use it yet); an action row carries `action`; `enabled:false` is a greyed
row. `race` appears from `stage=loading` on a race's own loading screen, and is what the loader
was handed: `source`, `craft_source` for a remix, `track` (the circuit's archive entry) or
`track_file` (a `--track-file` manifest), `team`, `variant`, `mode`; on `stage=race` it adds the
loaded `title`. In the menus it is absent: a pick still open in a picker has not reached the
launch options, so reporting them there would mislead.

**A step waits for what the last press asked for**: a campaign screen, a language or mod
reload, a dropped screenshot and Pure's row art are read on a worker and land a few frames
later, so every step first waits for them, as for a page transition.

**Timeouts and failures** are the run's exit status. Each waiting step has `within N` ticks
(default 1800, thirty seconds of game time); ticks spent on a loading screen are not counted, a
step has 300 s of wall clock besides, and waiting frames run at real time so the threads the menus
start (the custom-track check, the picker's distance worker) get the time a window gives them.
`select` fails at once, without a timeout, when the row is not on the screen, listing the rows
that are:

```text
Error: drive: step 5 (line 1): select "nonesuch" within 1800: no row "nonesuch": page "race" has rows ["race.mode", "race.class", "race.weapons", "ai.difficulty", "race.kill_target", "launch_race", "BACK"]
  last state: {"tick":55,"stage":"menu","page":"race","screen":{"kind":"page","id":"race", ...}}
```

RACE REMIX (the official mod `oag.remix`, so from a checkout with `assets/mods/official`)
with a track file (`OAG_TRACKS` names the directory the CUSTOM title scans). A mod's page id
is `<mod id>/<id>` and its settings `mod.<id>.<key>`:

```sh
OAG_TRACKS=crates/trackfile/tests/fixtures oag-game data/images/pulse-psp-eu.chd --no-audio \
  --no-intro --drive 'boot; select remix; press cross; until page=oag.remix/remix
    set mod.oag.remix.track_title=CUSTOM; set mod.oag.remix.track=oval.track.toml
    select launch_remix; press cross; until stage=race within 3000'
```

**Making a screen drivable.** `app/drive.rs` builds the state from the stage on screen and keeps
no list of pages: a menu page reports its entries, a picker its entries and which buttons move it.
The join screen (LAN's and online's lists and rooms too) reports its rows by name (`seat(0)`,
`start`, `action(1)`), so a script can `select` one that arrives over the network.
A screen over the menus that reports no rows (a prompt, the campaign grid) shows
as `screen=<kind>` with an empty row list, so a script can wait for it and `press` through it;
giving it rows is one more arm in `drive::screen`, and `select` and `set` work on it unchanged.
The tests are `crates/game/tests/drive_ground_truth.rs` (disc-backed, `#[ignore]`d) and the unit
tests of `oag_game::drive`.

## Proving the window by hash

`--hash-at-tick N` (`dev-cli` builds) steps a window's race to tick `N`, prints
`tick N final_state_hash <hex>` and quits. A `--race --screenshot --ticks N` run prints the same
line, so run both with the same `--seed`, `N` and other race flags to check a change to the
window's own path (`Session::frame`, the stages).

A matching hash shows the window path stepped the same race as the headless one and reached tick
`N` without panicking. **It says nothing about what was drawn or presented** (the hash covers the
simulation only): compare screenshots for that.

```sh
oag-game <image> --race --seed 7 --hold cross --no-audio --ticks 900 --screenshot <png>
oag-game <image> --race --seed 7 --hold cross --no-audio --hash-at-tick 900
```

While the option is armed:

- the race's input comes from `--hold`, `--press` and `--input-script`, as in the headless run,
  and the devices do not reach the craft (a pad's START would still pause it);
- the pre-race flyby is left out, and losing focus does not pause;
- a race that finishes before tick `N` ends the run with an error and no line, because a
  window stops stepping a finished race differently from a capture. Keep `N` before the finish.

One view and no network only. Tick 272 ends the countdown, so a smaller `N` compares a craft
that has not moved. It also works under `--drive`, whose script then ends with "the game quit".
`drive_ground_truth::hash_stop` holds that path to the capture's hash.

Measured 2026-12-22 on a bare Xvfb with lavapipe (member rules, "Display"), `--seed 7 --hold
cross`, EU Pulse PSP and EU HD/Fury, window equal to headless at both ticks:

| Title | Tick 400 | Tick 900 |
| --- | --- | --- |
| Pulse | `715f7cf5dc8b7bd9` | `32b0a018c1720ddc` |
| HD/Fury | `7f9fa976af52be8b` | `6c00954df7900c3c` |

The hashes move with the simulation; the table records that the two paths agreed, not a
reference to hold.

## Adverts in a capture

A Pure circuit's colour billboard slots draw from a pool shuffled once per load. A race takes the shuffle's seed from
its own seed and the circuit, so `--race` and headless runs are the same every run. `--advert-seed` sets the
original's instead, to compare a picture card for card: `0x44765ab3` is the raw bits of `0x08a8e7d0`, a number
without `0x` is the original's application clock in seconds. No effect on another title
([`billboards.md`](../ghidra/functions/psp-pure-usa/billboards.md)).

## Either disc

The first positional argument is any Pulse source, and that now includes the PS2
release:

```sh
just play data/images/pulse-ps2-eu.chd --race
just play data/images/pulse-ps2-eu.chd --race --screenshot /tmp/ps2.png --ticks 60 --hold cross
```

Nothing else about the command changes, and that is the finding rather than a
convenience: **the archive layout was the whole of the difference.** The entry
names are not per-platform - the PS2 disc carries
`Data\Ships\<Team>\handlingstats.xml` and `Data\Environments\<n>_Track\track.vex`
under the names the PSP uses - the [handling schema is the same one](../formats/handling-stats.md#the-ps2-release-ships-the-same-schema),
and the mesh and collision decoders already read both. So `--track` and `--team`
mean the same thing on either source, and no flag selects a platform.

What the game used to do instead was spell the PSP's layout out:
`PSP_GAME/USRDIR/Data.wad`, hardcoded, so the PS2 disc failed at the first read.
`oag_assets::Layout` replaced that. It looks at the source's own file list
and takes the first archive it recognises, `Data.wad` or `WADS2.WAD`, plus the
companion beside it, `FE.wad` or `WADSP.WAD`. **Found by name, not derived from
the platform**, which matters because the PS2 archives sit in a directory named
after the disc's serial - `54748/` on SCES-54748 - so a path constant would be
right for one pressing and wrong for the next. The reported platform comes from
[`oag-disc`'s identification](../ps2/pulse-disc-layout.md) and is used for the
report line and the error text, never to choose a decoder.

A PS2 `.vex` declares one `Texture` node per texture same as the PSP's, but no
pixels: they are separate archive entries gathered into a nested WAD of
Graphics Synthesizer upload packets. The lookup is solved the same way for a
ship and a track's own `.vex` - the texture set is the archive entry directly
before the model's own entry - checked independently against every team on
the roster and every circuit: `Assegai\Ship.vex` fills 5 of 5 texture slots on
the PS2 same as the PSP's 8 of 8 (a *different* model: the PS2 one is about 4x
the PSP's triangle count, not a downgrade), and `16_Track\track.vex` fills all
140 of 140 - see [ps2-texture](../formats/ps2-texture.md). 27 of the 32
`<n>_Track`/`track_reversed` pairs on the disc fill completely this way; the
other 5 are short 1 or 2 slots (never more), which the load report still
names rather than guessing at. What this rule does not cover is a model built
from several small pieces sharing one atlas - a genuinely separate, smaller
problem, since the ship/track case is one model to one dedicated set.

The report is keyed on **unfilled slots, not on an absent texture list**, and the
distinction matters: the driveable ribbon is generated geometry that declares no
slots at all on either disc, so reporting it would blame a PS2 texture gap for a
mesh that was never textured and never came off a `.vex`.

**The boot movie now has a picture.** The PS2 ships no `.PMF` in any archive at
all; its intro is a raw MPEG-2 program stream loose in the ISO filesystem -
`DATA/MOVIES/INTRO512.PSS` (512x512, 25 fps) or `INTRO640.PSS` (640x448,
29.97 fps), which measure as the PAL and NTSC cuts respectively.

**The looping menu backdrop decodes too now.** `BG512.IPF`/`BG640.IPF` sit
beside the intro and carry no MPEG program stream at all, so they got no free
ride through `ffmpeg` the way `Intro` did; the container is documented in
[ipf.md](../formats/ipf.md) and the payload turned out to be IPU video, which
`ffmpeg` does decode once the fixed-slot framing is swapped for its own `ipum`
header. `just play data/images/pulse-ps2-eu.chd --movie 'Data\Movies\Backdrop.ipf'`
plays it. Nothing in the boot sequence reaches `FE Screen` yet, so it is not
*looped as the menu backdrop* - that is front-end work, not format work.

[`oag_assets::read_loose_file`](../../crates/pulse/src/lib.rs) finds
any of the four on the disc's own filesystem the same way an archive is found by
name - trailing path components, case-insensitively - rather than by hash, and
[`movie::open`](../../crates/game/src/movie.rs) dispatches on the blob's own
magic (`PSMF`, the MPEG program stream's `00 00 01 BA` start code, or `IPUF`)
rather than on which platform it came from. `512` is tried first for the disc
this project reads (EU/PAL); see
[pulse-disc-layout.md](../ps2/pulse-disc-layout.md) for the selection mechanism
this was checked against, and
[`boot::LOOSE_MOVIES`](../../crates/game/src/boot.rs) for the name table, which
is the original's own (`Movie_ResolveSourcePath`) rather than ours. A movie
**named** with `--movie` and not found is still an error: the defaults are
defaults, and a source that lacks one is answering a default, where `--movie` is
a request.

**The picture was stretched at first, and that was this build's bug, not the
original's.** `INTRO512.PSS`/`INTRO640.PSS` both declare a 4:3 display aspect
(non-square pixels), and the front end's video quad always filled
[`SCREEN`](../../crates/ui/src/frontend.rs) (480x272, ~16:9) exactly, which
was right for a `.PMF`'s square pixels and wrong for this. Checked against the
PS2's own `Skin.xml`: its `Movie` widget declares no `width`/`height` at all,
unlike the PSP's, and the black `Image` behind it is `640x448` - the NTSC
cut's own decoded resolution exactly. So the original's front end and the
video shared one native buffer with nothing to stretch; the squash was this
build treating every source as PSP-shaped regardless of what it opened.

**Then it was pillarboxed, and that was wrong too.** Boxing it to the declared
4:3 believed a tag the picture does not honour: the film's closing logo is the
same artwork as `pulse_logo.mip`, and measured against the PSP front end drawing
that texture it wants 16:9, not 4:3. Both PS2 containers now report the frame
they were cut to fill (`movie::PS2_DISPLAY_ASPECT`), which is
`frontend::Space::PS2`'s own display aspect, so `frontend::pillarbox` returns
the whole screen and the boxing is left for a movie that really does disagree
with its screen. See [aspect-ratio](../ps2/aspect-ratio.md).

The rest of the PS2 front end gets **further than expected**, and this was measured
rather than assumed: `WADS2.WAD` carries `Data\Plugins\PI001\GUI\Skin.xml` under
the PSP's own name, and it boots to 11 screens, 56 globals, five language plugins
and a 1,724-string English table. Two things there do not resolve, both
degrading to a report line: the `.fnt` font entry exists but is zero bytes, so the
menu draws in the built-in 5x7, and the front-end images are under neither
`Data\FE\Images\pulse_logo.mip` nor `gameshare_backdrop.mip`, so the sprite sheet
is empty.

One finding worth recording separately, because it is about the *original* rather
than about this build: the PS2 screens name their movies `Intro.pss` and
`Backdrop.ipf`, so the `Movie` widget's PSP rule of `src` **plus `.PMF`** produces
`Data\Movies\Intro.pss.PMF`. The `src` already carries its extension on this
release, so that name-building rule is PSP-specific - `movie::open`'s magic
dispatch is what actually opens the file now, not this name.

Expect a race to load more slowly off the PS2 disc. 5,861 of `WADS2.WAD`'s 7,200
entries are [LZSS](../formats/lzss.md) where no PSP archive compresses anything.

`--dry-run` is worth knowing about on its own: it prints what came off the disc,
including the values this mode has to make an assumption about, so the assumptions
can be checked against the numbers rather than taken on trust.

## How the front end hands over

The window, the GPU device and the surface are created once and both halves draw
through them; what changes at `Launch Game` is only which stage owns the frame. The
front end reaching that state is the whole of the trigger - `Frontend::is_finished`,
which the state machine sets on entering it - and the load happens on the frame
*after* the one that drew it, so the last front-end frame is on screen while the
track is read.

There is no menu between the picker and the grid, because there is no menu: the
original's `MainMenu_Definition.xml` is in the root XML's `LoadXML` list and none of
it is built. So `Launch Game` starts one race, on the track and in the ship the
command line names, which is [documented as a
divergence](../architecture/frontend-boot.md#where-we-knowingly-differ) rather than
presented as the original's flow. Nothing about a race is chosen from a menu yet.

A load that fails - a missing track, a model that will not decode - is reported and
the front end stays on screen, rather than the window vanishing.

## The window, and the shape it is given

The window asks for 1440x816, three times the PSP's own 480x272, and it asks as a
**fixed** size: that sets its minimum and maximum to the same value, which is the
signal a tiling compositor floats a window on instead of squeezing it into whatever
column its layout has. Measured under niri, which tiles the window to a 948x1152
portrait slot without it. It is an early-stages default, not a claim that a game
window should never resize.

On a monitor too small for it (a 1366x768 laptop, Full HD at 125 % or 150 % scaling) the first window
opens smaller, in the same shape, at nine tenths of the monitor: a windowed window has no resize
handle, so what hung off the screen was out of reach. The saved size is not changed. Under Wayland the
size is left alone: the compositor places the window, and winit reports a fractional scale rounded
up.

The renderer does not rely on it. A field of view in a data file is only defined at
the shape it was authored for, and the original renders into 480x272 and nothing
else, so any other window shape needs a choice. The choice, in
`oag_mesh::camera::fit_vertical_fov`: at the PSP's aspect and anything wider the
authored value is used unchanged, and below it the vertical field opens up by
exactly enough to hold the horizontal field the authored shape would have had.
Without it a portrait window crops the sides away - the track edges leave the frame
and the ship fills a slot - which reads as a broken camera when the camera and its
data are both fine. It is a presentation choice and not a reading of the game, so it
carries no confidence score; what it is *not* allowed to do is change the picture at
the authored aspect, and a capture at 1440x816 is byte-identical across the change.

`--size` renders a capture at any shape, which is how that is checked without a
compositor:

```sh
just play --race --art --size 948x1152 --screenshot /tmp/tall.png
```

## What is drawn

The **driveable ribbon** by default, exactly as [`oag-view --track`](oag-view.md)
draws it: the track surface from the spline's own half-widths, the authored racing
line in yellow, the AI corridor edges in green. That is the geometry the simulation
spawns on, so a picture of ship-plus-ribbon shows directly whether the ship is where
the physics thinks it is. `--art` draws the track's art meshes instead, which looks
more like a game and proves less.

Both go through `oag-render`'s one mesh pipeline, the same one the asset viewer uses.
Drawing the art once is worth doing as a check in its own right: the ship sits on the
art surface in the same place it sits on the ribbon, so the three decodes that had
never been seen together - spline, collision and render geometry - are in one world
space.

## Where the numbers come from

Everything is read from the player's own disc; nothing in this mode is tuned, and no
physics constant is adjusted from here.

| Thing | Source |
| --- | --- |
| The spline | the track's `WO Track` node, via [`track`](../formats/track.md) |
| The pose a ship starts in | the track's [`Start Position`](../formats/track.md#start-position) node, falling back to the spline when a track has none |
| How high above the track it starts | cast onto the collision mesh under that slot — the authored `y` is not a ride height |
| What the hover probes hit | the track's [collision nodes](../formats/collision.md) |
| Every force-law parameter | the team's [`handlingstats.xml`](../formats/handling-stats.md) |
| The chase camera's seven values | that file's `<ExternalCameraFar>` |

The four pre-scaled handling fields are scaled exactly once, inside
`oag_gameplay::handling_for`; see the
[handling-stats page](../formats/handling-stats.md).

### Four readings this mode had to make

Each is a decision the data forced and none of them was recoverable from the
executable, so each is recorded here with a
[confidence score](../reverse-engineering/confidence-rubric.md).

**`fov` is degrees** (confidence 85). The unit is not recovered, and
`oag_race::chase_rig::ChaseParams::fov` deliberately refuses to guess, so the
conversion is written at the call site in `race.rs`. Every camera block on the disc
carries a value in the sixties or seventies, which is a normal field of view in
degrees and an impossible one in radians.

**`pos_length` is negated on the way in** (confidence 80). `oag-render` documents
`ChaseParams::pos_length` as a positive distance *behind* the ship and computes the
eye as `position - forward * pos_length`. The disc stores a signed offset *along*
forward instead: every external camera block observed has it negative, and the
`Close` camera - the one that sits nearer the ship - has the smaller magnitude, which
fits that reading and no other. Passing the file's value through unchanged puts the
eye in front of the ship looking further ahead, so the ship is behind the camera and
nothing of it is drawn. `chase.rs` calls that mistake "obvious on screen, so this one
is cheap to check once there is a ship to look at"; this mode is that check, and the
negation is its answer. It arguably belongs in `oag-render` rather than here.

**A ship starts at `ride_height` above the surface line** (confidence 70). Three
candidate heights exist and they are three different quantities:

- `track::HOVER_LIFT`, the three units the load pass lifts each *AI-line* control
  point by, which says nothing about ships. Starting there leaves the suspension
  compressed by the difference, and one frame of the spring at that compression
  throws the ship clear of the track. That was measured, not predicted.
- `hover::target_height`, the height the spring holds, which on the observed data
  comes out **greater than the probe raycast length** - so a ship starting at its own
  target height cannot see the ground and begins in free fall.
- `ride_height`, which is both the raycast length and the primary term of the target.
  A ship starting there is in contact on its first frame.

The third is what is used, and the second is a finding in its own right; see below.
Note that "in contact" means one of the two probes: they sit fore and aft along the
hull, so at exactly the cast length they straddle the limit and one drops out.

**A `.vex` ship is authored nose along `+Z`** (confidence 85), while
`oag_physics::Body::forward` is `-Z`. Drawn straight from the body's orientation the
ship therefore faces *backwards*, and since the chase camera sits behind the body -
which is the model's nose side - what you get is a head-on view of a ship that is
driving away from you. `race.rs` composes a half turn about the model's up axis,
`MODEL_YAW`, at the boundary between the body and the drawn model; `oag-view --mesh`
is untouched, because a viewer shows a model in its own space.

That is measured, not assumed. Sliced along `z`, the default team's hull is 5.3 units
across at the `-Z` end, carries the model's full height there and 1,175 of its 1,334
vertices, and tapers to 0.9 across at the `+Z` end. The wide, detailed,
full-height end of a racing ship is its engine block; the narrow tapering end is its
nose. It is 85 rather than higher because it is an inference from the shape of one
team's hull - nothing in the executable has been read that states the convention.

## What it actually does, and what it does not

Everything below was measured on the USA PSP disc with **Assegai in the Venom class
on `16_Track`** - the reference scenario every PPSSPP capture uses, which
`race::DEFAULT_TRACK`/`DEFAULT_TEAM` now default to exactly - with thrust held from
the first tick. It is reproducible with the command under [Running it](#running-it)
and asserted by
[`race_ground_truth.rs`](../../crates/game/tests/race_ground_truth.rs).

**What works.** A ship spawns on the racing line the right way up, its hover probes
find the track's collision geometry, and it accelerates forward - along its own
forward axis, not merely somewhere - down the spline. Over two seconds it is in
contact on **120 of 120 ticks with both probes on every one of them**, holding a hover
height between 3.8 and 4.4 against a 4.125 target, and never more than 4.3 units from
the spline against a 114-unit envelope. Every downward probe from a spread of two
hundred samples along the whole spline finds collision geometry within one probe
reach, so the spline decode and the collision decode agree about where the track is,
and `--art` shows the art meshes agreeing with both.

### Walls now push back

A ship no longer passes through track walls. `oag_physics::wall` runs at the end of
every `step`, after the integrator, and pushes the hull back out of anything it
ended up inside, removing the inward velocity with restitution.

Three parts of it are read off the original, and the rest is not:

- **The hull is a box**, and its extents are the ship's own `<Misc width height
  length/>`. No dimension here is invented.
- **Restitution is `0.05` for `Wall`.** The file's `-1.0` for floors is a
  **sentinel meaning "never bounce"**, not a coefficient - implementing the
  literal would add energy on every contact - so it is carried as `Option<f32>`
  and combined by a rule that forces zero when either side is a sentinel. See
  [collision.md](../formats/collision.md#surface-types-and-the-friction-sentinel).
- **Contact generation is box-against-triangle**, as
  [the RE page](../ghidra/functions/psp-pulse-usa/collision.md#raycasts) records.

**The response law itself is an implementation choice, not a reading.** The
original's contact *generation* is documented - a per-triangle separating-axis
reject then ten box sample points, into 0x40-byte slots - but what consumes those
contacts is not, so this is an ordinary projection: push out by the penetration
depth, then remove the inward velocity and give back `restitution` of it. M3's
trace comparison is what will replace it. It runs as a projection after
integration rather than as a force term deliberately: a contact spring stiff
enough to stop a ship inside one frame is exactly the stiffness an integrator that
evaluates force once and holds it across three sub-steps cannot carry.

Four consequences worth knowing before reading the picture:

- **Only walls respond.** `Floor` and `MagFloor` are skipped because the hover
  spring owns them, and a lateral probe firing on a floor would shove a
  hard-banked ship sideways off a surface it is meant to be resting on. `Reset` is
  skipped one layer down by the raycaster. So in a real race the contact
  restitution is always `0.05`.
- **A swept query catches tunnelling.** Walls are zero-thickness single-sided
  shells, so a ship that crosses one within a frame is past every hull probe. One
  ray along the frame's displacement covers that case.
- **No angular response.** Contacts apply at the centre of mass, so a glancing hit
  slows a ship without yawing it. The original's contacts carry a point and would
  produce torque.
- **One contact per frame**, the deepest. The original keeps 128 slots, so a ship
  wedged into a corner resolves one wall per frame rather than both.

Pinned by unit tests in `oag_physics::wall`, by two end-to-end tests in
[`ship_dynamics.rs`](../../crates/physics/tests/ship_dynamics.rs) - one that a ship
flown at a wall stays on the near side and turns round, one that a flight over open
floor is bit-identical with and without a distant wall - and, against real track
geometry, by
[`wall_collision_ground_truth.rs`](../../crates/raceplay/tests/wall_collision_ground_truth.rs).
That last one is the only test that sees a shipped wall's own winding, scale and
triangle density; the synthetic ones author all three. **It passes against the
real disc**: the hull measures 5.5 x 3.5 x 13.0, read from the **ship's** own
`<Misc>` (Assegai in the Venom class - nothing about the hull comes from the
track), and a ship fired at a real wall triangle on `16_Track` stops 6.5 units
past the plane. That is exactly half the hull length, which is where a box that
size comes to rest, and it turns round.

Collision *response* beyond this - damage and the shield pool - is not
implemented.

### Reset zones respawn the ship

`Reset Collision` geometry is a trigger, not a surface: touching it puts the ship
back on the track.
[collision.md](../ghidra/functions/psp-pulse-usa/collision.md#surface-types-in-practice)
records that at confidence **86**, and that is the whole of what is recovered -
**where** the ship respawns to is not recorded anywhere.

So the two halves are split by how well evidenced they are:

- **Detection** (`oag_physics::reset`) follows the evidence. It reuses the hull
  probes and the swept ray from the wall constraint, and requires no penetration
  depth, because a trigger volume is touched rather than pushed against.
- **Recovery** (`race.rs`) is a **guess, scored 40**. The ship goes back to the
  racing line at spawn height on the spline sample nearest where it was *before*
  the tick that triggered - the same code path the race start uses. The likelier
  real mechanism is a last-passed checkpoint or track section; `Ship::segment` is
  the field that would hold one and nothing populates it meaningfully yet.
  Velocity, orientation and every control state go to zero, because
  `Ship::place_at` resets the whole physics state. Whether the original preserves
  any speed through a respawn is also unrecorded.

**Reset detection deliberately does not go through the `Raycaster` trait.** That
returns the nearest hit across every collider, and `include_reset` only makes
`Reset` a *candidate* - so a reset volume below the track is always masked by the
floor in front of it and the trigger would essentially never fire. `reset::contact`
walks the collider list itself and queries only the `Reset` ones.

Two guards, because a respawn loop is indistinguishable from a hang: a 30-tick
cooldown, and a give-up after five consecutive respawns that prints a complaint
instead of freezing the race.

**The default track has no reset zones.** Measured on the USA PSP disc,
`16_Track` carries 66 wall, 123 floor, 7 mag-floor and **zero** reset colliders.
Of the tracks checked, `01`, `03`, `04`, `05`, `07`, `09`, `10` and `13` have
them and `02`, `06`, `14` and `16` do not, which matches
[collision.md](../formats/collision.md)'s census of 26 reset nodes across 40
tracks. To see one in `just play`, pass `--track` for one of the tracks that has
them; `oag-view --collision` prints the per-class census for any track.

**Confirmed against real disc data**, not only synthetically: flown into a real
reset triangle on `03_Track`, the ship respawns 4.0 units from the nearest spline
sample. See
[`reset_zone_ground_truth.rs`](../../crates/raceplay/tests/reset_zone_ground_truth.rs).

### The suspension was never the problem: the default track was

This section previously recorded a growing oscillation about the hover target that
cost the ship its probe contact at about 100 ticks and threw it clear by 166, with a
missing inertia tensor as the amplifier and single-probe contact as the trigger - the
ship was grounded on 83 of 120 ticks and on *both* probes on only 6. **That was a ship
being flown over the wrong track's collision geometry.**

The scenario is Talon's Junction White, and the directory holding it was assumed to be
`01_Track`. It is `16_Track`, which is the first `<PI_Track>` in
`Data\Plugins\PI001\Definition.xml` at `soundregister="1"`, where `01_Track` is
`soundregister="18"`. The decisive evidence is geometric rather than nominal: the 200
recorded positions of a real capture of this scenario were cast against every track on
the disc, and `16_Track` is the only one that finds geometry under **200 of 200** of
them - at a mean height of **4.002**, against the `4.125 - 0.147 = 3.978` this
project's own hover spring independently predicts for a ship at rest. Every other
track and every sign convention misses outright or lands tens of units away.

Three things follow, and the third matters most:

- The suspension numbers above are what a working air cushion looks like, and both
  `TARGET_GLOBAL_SCALE = 0.75` and the `<Misc>` box inertia are corroborated rather
  than merely plausible - the measured 4.002 is the height they predict.
- The trace comparison's headline finding, that `grounded` read `0.0` from the very
  first tick while the recording read `1.0` on all 200, was **track selection, not the
  force law**. With `16_Track` the two agree exactly for the first 29 ticks.
- A wrong *name* produced a symptom that read as a wrong *force law*, and three
  separate physics explanations were built on top of it. The check that broke it -
  cast the recording's own positions at every candidate and see which one the ship is
  actually standing on - needs no disassembly and takes a minute.

### The ship stays on the track now

**It used to be thrown off, and that limitation is retired.** A ship at full throttle
left the 114-unit envelope at about tick **257** - not by falling off the surface but
by carrying far more speed into a corner than the corner would take. What fixed it is
the wall contact response in `oag_physics::wall`, matched to the `3.67 %`-per-frame
speed loss measured off a real capture.

Measured over ten seconds of the reference scenario, and
[asserted](../../crates/game/tests/race_ground_truth.rs) rather than remembered:

| | |
| --- | --- |
| Worst distance from the spline | **27.2** of a 114.0 envelope, at tick 520 |
| Grounded | **600 of 600** ticks |
| Respawns | **0** - it stays on by driving, not by being put back |
| Non-finite | never |

The test that recorded the old failure said to delete itself once the physics improved.
It has been replaced rather than deleted, by the same measurement asserted the other
way round, so a regression that threw the ship off again would be caught.

### What still does not match: the speed, and the trace comparison

**The speed is not the original's.** This run peaks at about **122 units/s**; captures
of the same scenario hold **23.6 to 25.1**. What that difference means took two wrong
diagnoses to establish and is worth not re-deriving:

> **Superseded (2026-07-28).** This section used to read "there is no speed
> equilibrium", with a factor of ~17 attributed to the thrust side. The
> standing-start capture inverted it: the force law is correct end to end (rms
> `0.127` over a 47-unit launch), and the "equilibrium" the old captures held was
> the **wall** setting their speed - both were recorded in sustained wall contact
> for their entire length, losing `3.67 %` of their velocity per frame in a
> post-integrate contact pass no force accumulator can see. There is no speed
> equilibrium on a clean straight, and there should not be one. See
> [force-balance-ground-truth.md](../physics/force-balance-ground-truth.md).

So a peak of 122 on a mostly wall-free run is not by itself a defect, and **no
constant is tuned to bring it down**: every constant on the thrust side is confirmed at
instruction level and the drag coefficients are confirmed in both binaries. What is
genuinely open is on the contact side, and it is where a trace comparison still
diverges:

- **Contact generation.** The premise this entry carried - that no capture has more
  than 60 consecutive wall-free ticks - is **retired**:
  `data/traces/talons-junction-time-trial-lap.csv` is 95.2 % wall-free with a
  longest clean run of 313 ticks, and
  [cornering-ground-truth.md](../physics/cornering-ground-truth.md) measures the
  force law against it. What remains open is the crate side: replaying that lap's
  own input script through `oag-trace run --script` tracks the original to under a
  unit for 75 ticks, then leaves the surface for good at tick 313. That is contact
  generation, not the force law.
- **The angular response.** `crates/physics` resolves contacts at the centre of mass,
  so the original's `cross(r, impulse)` torque and its contribution to the resolver's
  denominator are both absent. That is the largest remaining gap between this crate's
  contact response and the original's.

One other known gap, expected: an **inverted ship falls off**, because the
magstrip magnetic hold is not decoded and not implemented (see
[physics](../physics/README.md)).

**The sideshift used to be listed here and no longer is.** Its binding is
recovered - see
[input-bindings.md](../ghidra/functions/psp-pulse-usa/input-bindings.md) - and the
manoeuvre works in a race: **double-tap `Q` or `E`**, the keyboard's left and
right airbrakes, within a quarter of a second. That is the *veteran* scheme,
which is also the original's shipped default.

Checked through the race loop rather than only in unit tests, because the
race's edges come from a different producer than a scripted replay's:

```sh
just play --race --screenshot /tmp/shift.png --ticks 260 --log-every 260 --hold cross --press l
```

`--press` reaches the race now, not only the front end. Against the same run
without it the ship ends **28 units further to its left**. It is also much
slower, and that is not a bug: `q` is one key for both the airbrake *axis* and
the sideshift *button*, so pulsing it pulses the aerodynamic brake as well.

The *novice* gesture is `--scheme novice`, or `[controls] scheme = "novice"` in
the settings file: hold `Q`, centre the stick, flick. The flick has to arm - the
stick must be near centre while the button goes down - so a pilot already
holding it over gets nothing, which is the original's own latch and not a
deadzone.

The scheme is resolved once at startup and not re-read, deliberately: swapping
mid-race would leave a half-finished gesture armed in `ShipState`. That is also
why the `SIDESHIFT` row on the CONTROLS page applies to the **next** race rather
than the one being driven, the way `BOOST FOV KICK` does.

`--race --hold cross,l --press left --scheme novice` against the same run under
`veteran` puts the ship somewhere else, which is how the flag was checked
against the real loop rather than only in tests. **Do not read a displacement
off that pair** - the ship is steering hard and nearly stopped on the airbrake,
so the two runs differ in heading as well as in position. The measured novice
number is `oag-trace drive`'s, on `verification/scenarios/sideshift-flick.inputs`:
**4.0 units inside the shift's own 0.2 s**, against the same file under the other
scheme, where the steering is identical by construction.

## One thing `oag-render` could grow

It does not block anything; it is a place this mode reaches around a seam rather than
through it.

- **A view-projection writer.** `mesh_render::write_uniforms` computes an *orbit*
  camera from the model's bounding sphere, which is what an asset viewer wants and is
  not something a chase camera can use, so `race.rs` declares the shader's uniform
  block itself and writes the two matrices directly. A unit test asserts its size
  against `mesh_render::UNIFORMS_SIZE` so the duplicate cannot drift silently.

## Music controls in a race

Six pad actions steer the race music while a race is running and not paused (`oag_input::music::MusicAction`,
glued by `oag_game::music_pad`). Output only: they never reach `World`, the state hash or a replay, and
the keyboard has no route. A press made in a menu or in pause is spent there and does nothing on resume.
Nothing is bound by default. A player binds an action in `settings.toml`, no rebuild:

```toml
[controls.music]
music_up = "RightThumb"       # right stick click
music_down = "LeftThumb"      # left stick click
next_song = "raw:300"         # a control only a code names, e.g. a back paddle
```

Keys: `show_song`, `restart_song`, `next_song`, `previous_song`, `music_up`, `music_down`. A value is a
button name (`South`, `East`, `North`, `West`, `C`, `Z`, `LeftTrigger`, `LeftTrigger2`, `RightTrigger`,
`RightTrigger2`, `Select`, `Start`, `Mode`, `LeftThumb`, `RightThumb`, `DPadUp`, `DPadDown`, `DPadLeft`,
`DPadRight`; any case) or `raw:CODE` (decimal or `0x` hex). An unreadable value, an unknown key, or a
control that is also a game button logs one `warn` naming the key and leaves that action unbound; an
action never bound is not written to a fresh file. The table is `oag_input::music::MusicBindings`, read
by `oag_game::settings::Controls::music_bindings`.

To find a control's value, run `oag-game --probe-pad --no-audio` and press it: each press and release of
every connected pad prints as `NAME: pressed RightThumb (code 318)` (or `raw:CODE` for an unnamed control, and
a note when it is a game button and cannot be bound). It opens no window and no audio; stop it with Ctrl-C.
The back paddles of the maintainer's 8BitDo Ultimate (2dc8:3109 dongle, 2dc8:3106 wired) sent no event the
kernel or `gilrs` reported when probed, so they stay unreachable until a remap makes one appear.

| Action | Gesture | Does |
| --- | --- | --- |
| Show song | press | shows the current song's name on the title's own now-playing display again |
| Restart song | press | seeks the playing song to its start (not a new song for the display) |
| Next song | press | the playlist's next index, wrapping |
| Previous song | press | the playlist's previous index, wrapping |
| Music up | hold | raises the music to the slider's maximum, then lowers every other bus together down to 25 % |
| Music down | hold | walks the same line back (restores the others first), then lowers the music to 10 % of its level |

- **The playlist** is one numbered list (the booted soundtrack, then enabled folders and discs). There is no shuffle,
  so previous is exactly the song that played before when the player has only gone forward. A list of one
  song, no race music, a song still held for the green light, or a track still being fetched: skip does nothing.
- **The volume line** is one integer position, so up then down returns exactly. A full sweep of either stage is 120 ticks
  (2 s). The trims sit on the mixer apart from the bus gains (`Mixer::set_bus_trim`), so HD's authored mix, which rewrites
  its bus gains every tick, does not undo them. The music's floor is 10 % of the player's level (-20 dB), never silence;
  a muted music slider does not go up. Nothing is saved: a new race, leaving or restarting a race, and any settings change
  put the player's settings back.
- **The song line**: Pulse, Pure, HD, Omega and 2048 all author a now-playing marquee, so show-song re-shows that and
  no title needs a line of ours. A split screen draws no marquee (`Race::now_playing`), so show-song is silent there. In the
  countdown restart and skip act on a song already sounding; the song is held for the green light on titles that hold it.

Evidence: `now_playing_ground_truth::pulse_pad_music_controls_move_the_song_and_leave_the_simulation_alone`
(restart seeks to zero, next and previous change the displayed song, the state hash equals a run with no pad input) and
the unit tests in `oag-sound` (`music_line`, `song_control`) and `oag-input` (`music`).

## Idle inhibition

On a Wayland desktop the window holds an `idle-inhibit-unstable-v1` inhibitor while
someone is playing, so a controller-only session is not locked or blanked mid-race. A
compositor counts only input it handles itself, and the pad is read straight from the
device, so without this a pad player looks idle to swayidle or a screen saver.

It is held while **a race is running and not paused (an attract demo is not, a `--wallpaper` is), or a pad was touched in the last
60 seconds** (`oag_game::idle::Rule`). A paused race, a finished one and a menu nobody
touches let the machine idle; navigating a menu with the pad does not. A minimised or hidden
window releases it, because the protocol is per surface. Only the first window holds it in
a `--windows` run. A compositor without the protocol gets one `debug` line and nothing else.

winit 0.30 does not expose the protocol, so the inhibitor is created on winit's own
connection from the window's raw display and surface handles (`oag_game::idle::wayland`,
the one `unsafe` block, scoped with a comment). X11, XWayland (so a gamescope session, whose
own session handles idle), Windows, macOS, phones, the web and `--screenshot` runs hold
nothing. It is output-side state: never in `World`, never hashed.

Checking it with no window on your desktop: start a private headless sway
(`WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1`, its own
`XDG_RUNTIME_DIR`), run `oag-game` against its `WAYLAND_DISPLAY`, and read `inhibit_idle`
from `swaymsg -t get_tree`: `true` in a `--race`, `false` in an untouched front end with no
pad attached.

## Requirements

A GPU with a Vulkan, Metal or DX12 driver, as for [`oag-view`](oag-view.md). The
screenshot path needs a device but not a display. The simulation itself needs
neither, which is what lets the ground-truth test fly a ship in CI-shaped
conditions - though it is `#[ignore]`d there, because it needs a disc image.
