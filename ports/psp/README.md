# PSP prototype

A prototype that answers questions before any backend interface is designed (ADR-0123,
section 3). Its own Cargo workspace: nothing in the main build, gate or release reaches it,
and it is not meant to be merged as it is.

`hello/` prints a line of text. `circuit/` draws the circuit of a pack with the GE: the pack is
made by the 3DS prototype's packer with `--psp`, and the reader, its camera and its path are the
3DS's. `build.sh` makes `EBOOT.PBP` files for `mipsel-sony-psp`.

```sh
cargo run --release -p n3ds-packer -- <pulse-psp-eu image>:PSP_GAME/USRDIR/Data.wad \
    'Data\Environments\16_Track	rack.vex' circuit.pack --psp    # in ports/n3ds
```

The pack is game content and is never committed. Put it beside `psp-circuit.EBOOT.PBP`
(renamed to `EBOOT.PBP`) in one folder.

`cargo-psp` is not on the pinned nightly as released: build it from `rust-psp` revision
`0aeb0b54` (the last before it requires nightly 2026-12-10), outside this repository, and put
it on `PATH`. The `psp` library comes from crates.io: a git dependency would clone all of
`rust-lang/rust` through a submodule.

Copy `EBOOT.PBP` to `ms0:/PSP/GAME/OAG/` on a memory stick of a PSP that runs homebrew, and
start it from the Game menu.

`physics/` runs the three committed physics rows on the PSP, one craft, and times them;
`build-hw-sqrt.sh` builds it with the Allegrex's `sqrt.s` in a patched copy of `libm`.

Three things any PSP program here has to keep to:

- The `psp` crate's allocator asks the kernel for a block per allocation, and thousands of
  small ones fail. Put many small buffers into one.
- `psp::dprintln!` after `sceGuDisplay` leaves the screen in 32-bit mode; only a display change
  at the next blank brings the 16-bit picture back.
- Nothing from `Kernel_Library` (`sceKernelCpuSuspendIntr` and its like). The kernel links it by
  writing one jump over a stub instead of a system call's two instructions, and the `psp` crate's
  stub keeps an address in the second word, the jump's delay slot. A PSP-3000 stops there with a
  bus error and, without PSPLINK, turns off (2027-01-01); PPSSPP does not show it.

`build.sh` (`circuit/`, `hello/`) does not build today, and neither takes
`psp-maths.py`: their `f32::trunc` is the crate's broken one.

### Memory

Measure with the word `console`: without it PPSSPP reads 5 MB more free than a console has.
Figures are the result files' `lowest free in the race`, which includes the load.

`alloc_impl.rs` cuts requests up to 16 KiB out of 256 KiB chunks and gives a larger one a
kernel block of its own, returned when freed. Its two entry points are kept out
of line: inlined at every allocation they were 938 KB of the program. A chunk holds its memory until `oag_trim_heap`,
which the menu calls between races, finds nothing live in it: without that the second race of a
sitting fails to load. It has to come before the menu is built again: built first, its few hundred
small pieces settled in the race's empty chunks and pinned up to 7 of them, 1.8 MB, through the
next load. The limit is 16 KiB because a race asks for buffers of 9 to 14 KB every
picture, which at 8 KiB made 243 to 447 kernel calls in lap 1 (PPSSPP, eight craft); at 16 KiB
it makes 0 to 2.

Every title's weapon and wreck effects are loaded. Pure's, measured in PPSSPP at a console's
memory with eight craft, four races in one start and rockets fired the whole time, leave at least
12.3 MB free in a race and 16.5 MB at the load on `08_Sinucit`, `09_Citta_Nuova_V`,
`03_Modesto_Heights` and `01_Vineta_K`. They take 540 KB of video memory (81 KB without), so
circuit data that fitted there stays in ordinary memory.

Pure's effects are heavier than Pulse's to draw: under constant rocket fire Pure keeps 2,200 to
3,500 particles alive against Pulse's 270 to 800. In PPSSPP, mean work time per picture on
`08_Sinucit` was 3.6 ms without them and 4.1 ms with them in a weapons race without forced fire,
and 14.3 ms under constant rocket fire (Pulse's `07_Track` in the same stress: 10.2 ms).

### Test words

`./build-race.sh` makes a player's build: `quick.txt`, the RomFS test files of the 3DS and
everything behind them are not compiled in (`ports/n3ds/drive/src/words.rs`). Everything in this
page that names a word, the recorded races and `field.bin`, and the link to a PC over USB need a
test build:

```sh
./build-race.sh --features test-words
```

A test build's `result.txt` says `test words: taken`; `usb.py start` and `tools/places.sh` refuse
a program without that line. A player's build also drops L held at the start of a race, which in
a test build races it silent.

Besides `records.toml` and `settings.toml`, a player's build writes `result.txt` (rewritten at
each start), `result-menu.txt` (a block added for each race raced from the menu, never emptied:
a long sitting reaches some 80 KB), `result-music.txt` (a line added each time the menu's music
stops), and `panic.txt` or `oom.txt` when the program fails. The cost is a card write on a thread
of its own as a race runs and ends, and files that grow until deleted.

### The memory ratchet

`check-memory.py` holds the figures of `memory-limits.tsv`: a figure may get better freely and
may not get worse. A deliberate rise changes the row in the same commit, with the reason in the
commit message; a clear gain (over 64 KiB) makes the script name the new figure for the row.
Its logic is tested by `python3 -I test_check_memory.py`.

| Row | Figure | Better |
| --- | --- | --- |
| `program` | the loadable segments of the program, `.bss` included (not the file's size) | smaller |
| `race <circuit>` | `lowest free in the race` | larger |
| `load <circuit>` | `lowest free loading the race`: the ISO's race data and pictures, before the race's own mark | larger |

`build-race.sh` checks `program` at its end and fails on it, in whichever form it built; no emulator or game data is needed. A test build is some 200 KB larger than a player's, so the row is the test build's.
The race rows are checked by hand, against the figures of one start of PPSSPP with `quick.txt`

```
front console image=pulse race=07_Track race=03_Track race=16_Track
```

and then, with `result.txt` left beside `result-menu.txt`:

```sh
python3 -I check-memory.py --program target/mipsel-sony-psp/release/psp-race.EBOOT.PBP <folder>/result-menu.txt
```

A circuit's figure depends on the races before it, so another `quick.txt` gives other figures.
A `load` figure is a peak several threads take part in: `07_Track`'s is 20,941,056 or 20,700,416 B
from one build, by their timing alone, and its row holds the lower one. A third race loads with a
slightly higher peak than the same race alone (19,965,952 against 20,344,320 B free on `16_Track`).
The last line says how far each circuit's program and race are from what a game gets on a
PSP-1000 (25,165,824 B): the program, plus what was free at the start, less the lowest free. It
fails nothing. The figures are the emulator's, not a console's.

The PSP builds each particle quad list to 384 quads (`oag_fx::psys::Cull::most`). Unbounded, a
player firing rockets without end on `16_Track` grew the lists past 1,900 quads and the lowest
free fell to 4.49 MB; bounded it is 6.56 MB, and the same race without weapons given keeps its
state hash and picture times (PPSSPP at a console's memory). Past the bound a particle is not
drawn.

`race/` is a Single Race of eight: `oag_raceplay` itself, loaded and ticked as the 3DS port
does it, built by `build-race.sh` against the real `std`.

### The menu

Measured on a PSP-3000 at 333 MHz. The result file says `menu loaded in` with the time.

| | before | now |
| --- | --- | --- |
| the menu is up | 6,871 ms | about 2,500 ms |
| a change of language | about 7 s | about 0.7 s |

One change of language, in ms: opening the disc 65 to 68, strings 200 (Spanish) to 296
(English), footer 7, menu tree 248, results screens 44, the race page's documents 17, circuits
and teams 14, setup, classes and modes 53, offer 10, the rest 11. It keeps the sheet and the
faces where the new language draws in the same ones, and loads the whole front end otherwise.

The menu draws with two lists, the chip a picture behind, as the launcher and the race do. In
pictures a second, two lists against one:

| page | two lists | one list |
| --- | --- | --- |
| main menu | 59.9 | 59.8 |
| options | 59.9 | 59.9 |
| campaign grid | 59.9 | 59.9 |
| campaign cells | 59.7 | 29.9 |
| Ship Select | 59.7 | 56.3 |

On the cells page building takes 6.1 ms and the chip 15.9 ms of the 16.7 ms a picture has, so
little more on cells or Ship Select halves the rate. Those pages fill about one and a half
screens, blended from 32-bit textures: the full-screen backdrop, about a fifth of a screen of
other sheet quads and a third to a half of text (counted in PPSSPP; the chip's time was not
split between them). The load before a page takes 0.66 s for the campaign grid and 0.53 s for
Ship Select, either way.

Whatever owns memory the chip reads holds `gu::Waits` as its first field, which waits for the
chip before the rest is let go. The console's latch of presses is read with the buttons, so a
press made while something loads is not lost. After 600 pictures of a visit the menu writes
`menu: 600 pictures in N ms, P a second`; `front onelist` in `quick.txt` draws with one list,
for comparison.

### The menu film

Pulse's menus sit on `Data\Movies\Backdrop.PMF`, H.264 at 480x272 and 29.97 pictures a
second. The port plays it through the firmware's decoder (`sceMpeg`, modules `AvCodec` and
`AvMpegBase`; `race/src/film.rs`). Pure authors no film. A title's `menu_backdrop` names it.

- A thread of its own, below the main thread (priority 33) and so below the music's decoder
  and the mixer, reads the film from the image and decodes into three 16-bit pictures. It
  writes only one that neither is the newest, nor is sampled by the display list being built
  or by the one queued. A decode that falls behind shows fewer pictures; no page waits for it.
- The still stays until the first picture is out. The draw list's `Draw::Video` is drawn by
  the port as 32-texel strips; the quads that lie under it are left out.
- Every call into the video firmware is the film thread's, from the modules' load to their
  unload, so no page waits in one. A thread silent for 3 s of menu pages, or without a first
  picture after 10 s, is given up: the still comes back and one line says why, with the step
  it was in. Such a thread keeps its memory and module, and no other film starts.
- A race gets back what the film took: the thread unloads `AvMpegBase` and is joined (2 s at
  most), and the memory is freed. `AvCodec` stays for the music.
- **The one difference from the desktop:** back from a race the film resumes at the key
  picture at or before the place kept, visibly, rather than at the place itself. The
  film has five key pictures and no entry map (`docs/formats/pmf.md`, "Starting a film part
  way"), and reaching the exact picture would decode up to 63 pictures unseen at menu start.
- Over PSPLINK, or where anything fails, the still stays and `result-menu.txt` says why. HOME
  leaves the thread running, as it does the music's.

It plays in the emulator and is not yet timed on a real PSP. After 600 pictures of a menu
visit, and again on leaving it, `result-menu.txt` gets the menu load time, the menu's pictures
a second, `film: read, key pictures, first picture, decoded, shown, skipped, decode mean,
worst` and the music's underruns.

A separate thread does not cover a firmware call that hangs holding a kernel, module manager,
card or Media Engine lock, which could still stall the music or the card, nor a crash inside
the decoder. The test words `filmhangload`, `filmhangdecode` and `filmslow` inject a load that
never returns, a decode that never returns and 200 ms a picture.

Each new song of a race brings up the desktop's song line (`oag_raceplay::now_playing`), with
the names read off the disc with the soundtrack.

### `psp` in `std`'s own lists, from a clean toolchain

Needs: `rustup toolchain install nightly-2026-10-08 -c rust-src`, `cargo-psp` as above, and
`python3`. Then `./build-race.sh`; nothing else is set by hand.

1. `build-race.sh` patches the third-party sources it fetched (see the script), runs
   `psp-std.py` to fit the `psp` crate to a real `std`, and calls `build-real-std.sh`.
2. `build-real-std.sh` copies `rust-src`'s `library/` to `target/real-std-library/` and runs
   `real-std.py` on the copy: `psp` joins the platform lists of `std`, with a read-only file
   system (`std-fs.rs`) and a clock through hooks the program supplies
   (`race/src/platform.rs`). The copy and its build directory are thrown away when
   `real-std.py` or `std-fs.rs` changes.
3. `__CARGO_TESTS_ONLY_SRC_ROOT` points `cargo -Z build-std` at the copy (an unstable
   internal of cargo: it can change under another nightly).
4. `memsize.py` asks for the large memory and `fix-prx.py` repairs the section offsets
   `cargo psp` gets wrong for this program.

### Flat shadows

A craft's shadow is a flat picture on the plane under it, where the desktop lays it on the
road. Kept for its cost on the PSP.

| What | Cost on a real PSP | Needed at |
| --- | --- | --- |
| laying the eight craft's shadows on the road | figure to be measured | `race/src/main.rs`, where the craft whose shadows are cast are picked |

### Textures in video memory

A texture in main memory is read by the chip over the bus the race's own code waits for. So each
race from the ISO copies its textures into the video memory above the picture's buffers before it
writes its lists (`race/src/video.rs`): the exhausts' and effects' (549,408 B on Pulse), the hulls'
(342,528 B for eight craft), then the circuit's, those most of its pieces use first, as far as the
room goes. 256 KB below the gantry's card stay free for moving adverts. The originals stay in main
memory. `result-menu.txt` says what found room (`video memory: ...`).

In a test build `video=none`, `video=effects` and `video=hulls` in `quick.txt` stop there, to
compare.

### Where the hot functions stand

The processor's instruction cache holds 16 KB, two lines to a set, and a picture runs far more
code than that. `build-race.sh` therefore links twice: `order.py` reads the functions' sizes from
the first link and gives the linker an order in which each function of `race/places.txt` starts in
its set, with functions no picture runs as filling. The code itself is the same. The build prints
how many stand in place and fails when too much of what runs has changed since the search; one that is
renamed or gone is left out, and the rest still fit.

`places.txt` was searched for against the instruction lines of race steps and pictures of seven
races, traced in a model of the processor: in the middle of the field, in the lead and with
Cannons. A function that grew much since then costs time, never correctness: search again after
large changes (`tools/README.md`, which has the model's figures).

The same code gives the same program in every folder, which `places.txt` needs: `stable-rustc.py`
stands before the compiler and names each crate by what it is. Cargo names a crate outside this
workspace by its absolute path, and the compiler's order and inlining follow the names; a second
folder then had 346 functions of another length. The wrapper the machine has set up
(`build.rustc-wrapper`) is still called.

Outside `ports/psp/` nothing is changed: the toolchain's `rust-src` and the fetched crates are
copied into `target/`, and the copies are what gets patched. Cargo's registry and git caches in
`CARGO_HOME` receive the dependencies, as for any build.

Its folder holds `EBOOT.PBP`, and from your own disc:

```sh
cargo run --release -p n3ds-check --bin field -- <pulse-psp image> <dir>   # in ports/n3ds:
                                                  # disc/, plans.bin, field.bin
n3ds-packer <image>:PSP_GAME/USRDIR/Data.wad 'Data\Environments\16_Track\track.vex' <dir>/circuit.pack --psp
#   also writes circuit.move; add --sky with <dir>/sky.pack for the sky, and --hull with a
#   craft's model for each <dir>/ship-<team>.pack
# and the three weapon models, from Data\Weapons\Rocket.vex, Pulse_Mine.vex and Pulse_Bomb.vex:
n3ds-packer <image>:PSP_GAME/USRDIR/Data.wad 'Data\Weapons\Rocket.vex' <dir>/weapon-rocket.pack --psp --weapon
#   likewise weapon-mine.pack and weapon-bomb.pack
```

All of it is game content and is never committed. The packs and `circuit.move` change with the
packer: take all of them from one build of it.

The races hand out weapons, as the desktop's do: SQUARE fires, CIRCLE absorbs, TRIANGLE looks
back, CROSS accelerates. Rockets in flight and laid Mines and Bombs are drawn as models where the
race says they stand (`race/src/weapons.rs`, `oag_raceplay`'s `weapon_poses`), from the packs in
the first race and from the disc in the second. A Cannon round is its own model, its bolt streak
and its muzzle flash (`oag_raceplay::cannon_quads`), and its wall sparks are a particle effect.
Flares, smoke, blasts, the LeachBeam's beam and the shield's shell are drawn too, for Pulse only
(see above). In a disc race the hull glows after an absorb (Pulse and Pure) and during the own
LeachBeam, and a boosting craft shows its plume (both Pulse's), by `oag_raceplay::craft_glow`, the
desktop's rule. The overlays are projected by the GE's texture matrix and the plume scrolls by
its texture offset. Not drawn: the missile lock reticle. Pulse's Quake lifts the road in a disc
race. Both races draw the circuit's speed pads and weapon pads in the race's colours
(`race/src/pads.rs`).

Pulse's wave lifts the road, its speed pads and its weapon pads by the desktop's own law
(`oag_raceplay::quake_ripple`, `n3ds_drive::road`). The GE draws the track file's own vertex
blocks, so `race/src/disc/ripple.rs` rewrites the 16-bit positions of the named vertices in the
file's copy and puts them back before the next picture. It waits for the GE first
(`gu::idle`), only while a wave stands, and that wait is part of the picture's work time. A race from a converted folder
leaves the road flat. Pure has no ripple (`docs/gameplay/weapon-lineage.md`).

On a real PSP (2026-12-30, silent, over USB, `give=quake fire` in every race, so far more
Quakes than in play: a stress, not a normal race; state hashes equal per pair):

| circuit | road lifted | pictures a second | work mean, ms | worst, ms | lowest free, bytes |
|---|---|---|---|---|---|
| 16_Track | yes | 39.3 | 26.20 | 58.05 | 14,232,320 |
| 16_Track | no | 45.9 | 22.22 | 52.48 | 14,385,920 |
| 07_Track | yes | 29.0 | 37.32 | 80.00 | 14,958,336 |
| 07_Track | no | 32.9 | 33.33 | 74.98 | 15,134,720 |

Craft are lit by the circuit's own lights, the tunnel scale and its point and spot lamps
(`oag_raceplay::craft_light`, the desktop's rule) on the GE's four hardware lights
(`race/src/lighting.rs`). Only the race read from the disc is lit: the recorded race of a
converted folder has no track file to read and stays unlit (a test path only). 
The hull's extra pass (the gloss) is drawn as the desktop's: the batches' second texture read by
the GE's environment mapping under the fixed light pair (`oag_mesh::mesh::shine_pass`), in the
race's colour, added (`race/src/disc/shine.rs`). Pure's hull batches weigh the pass by their own
texture's alpha, which this does not do, so they are not drawn and the load says so.

During a speed pad's boost and an absorbed pickup the race display glows: the mesh the 3DS draws
(`n3ds_drive::glow`, the HUD sheet read in the GE's block order) added over the display, the GE
having no bloom (`race/src/painter/glow.rs`). On a real PSP (2026-12-30, five craft in a pack,
glow drawn against not drawn; state hashes right):

| circuit | glow | pictures a second | frame mean, ms | work mean, ms | build, ms | lowest free, bytes |
|---|---|---|---|---|---|---|
| 16_Track | yes | 53.7 | 19.18 | 17.30 | 6.79 | 15,023,872 |
| 16_Track | no | 54.2 | 18.97 | 17.05 | 6.69 | 15,207,424 |
| 07_Track | yes | 50.0 | 20.89 | 19.52 | 7.54 | 15,581,952 |
| 07_Track | no | 50.9 | 20.39 | 18.92 | 7.29 | 15,581,952 |

That is 0.25 to 0.60 ms of processor time a picture, as measured: only part of it shows in
`build`, and the rest is unexplained (it may be code placement). The GE's wait was 0.03 ms in all
four.

Measured on a real PSP on 2026-12-28, a whole race with sound off, without and with the
lights: Pulse's 16_Track 52.8 and 52.6 to 51.7 pictures a second (work 16.7 to 17.2 ms a
picture, build 5.26 to 5.64 ms, 28 KB less memory free), Pure's Modesto Heights 57.7 to 56.3
(work 14.27 to 15.02 ms, build 3.34 to 3.84 ms, 55 KB less). The state hash at tick 1800 was
the same with and without.

For a test run (a test build, "Test words") `quick.txt` takes the words of the 3DS's test files (`race/src/script.rs`):
`give=<weapon>`, `again=<times>` (restarts a race a few seconds in), `fire@<tick>`, `absorb@<tick>`, `force-absorb@<tick>:<slot>`, `force-leach@<tick>:<target>`, `freeze@<tick>`
(the race stops, the picture goes on), `fire` (SQUARE on the even ticks; a Cannon never fires on it), `fire-held` (SQUARE held),
`hold` (CROSS held and no autopilot, since the autopilot ignores the triggers),
`arm=<slot>:<weapon>` (that craft is given the weapon again and again), `back` (the rear view), and
`noweapons` for a race without them, to measure what they cost (both result files say which
it was), and `console` to hold 5 MB from the start: a real PSP has that much less free than
PPSSPP gives, so a whole sitting in PPSSPP is run with it.

`front race=07_Track race=03_Track` in `quick.txt` is a run nobody attends: each named circuit
in turn, eight craft on the autopilot, everything drawn on every lap, figures in
`result-menu.txt`, then the menu. `quick.txt` is then renamed to `quick-done.txt`, so the next
start is a player's, on the launcher.

`pack=5` beside `race=` measures a race in the middle of the field: the autopilot eases off and
catches up to stay behind the first five rivals, who fly as they always do. The race is another
one, so its state hash is not the plain race's.

Pulse's and Pure's boot notice about saving comes before the menu (`docs/ui/save-notice.md`, "Boot
notice"), until OK, DON'T SHOW AGAIN is taken. A run with a `quick.txt` skips it unless the file holds the word `notice`.

Records and settings are written on a thread of their own, one write at a time, under the
desktop's save notice (`docs/ui/save-notice.md`, "The consoles"). For a test `quick.txt` takes
`saveslow=<ms>` (each write waits that long first), `savefail` or
`savefail=records|settings` (the next such write fails, once), and `savecut=main:<bytes>` or
`savecut=new:<bytes>` (that much of that copy is written and the writing thread then stops for
good, so the program can be ended in the middle of a save).

The program opens on the desktop's launcher when the card's `ISO` folder holds two PSP games it
can race (Wipeout Pulse and Pure), and on that game's own menu when it holds one. A run nobody
attends names the game with `image=<part of the file name>`, and takes the first one without it;
`launcher` with `image=` opens the launcher and picks that card by itself after a moment, to
measure what it takes.
Once a game is picked there is no way back to the launcher, as on the desktop, where QUIT
leaves the program: HOME quits, and the program starts on the launcher again. The launcher draws at once; the title's letters can turn into one another a few
seconds later. A race after it has one allocator chunk (256 KiB) less than one after a single
game, from slots left in size classes the race needs fewer of.

A race from the ISO plays the race's effect cues on the PSP's `sceSas`, keyed with the banks' own
PS-ADPCM (`race/src/sound.rs`, `docs/formats/psp-audio.md`, "The PSP's sound chip"). The announcer
speaks as on the desktop; no music. In a test build, holding L as a race starts, or `nosound` in `quick.txt`, races
it silent; `keylog` writes every cue, voice start, stop and hold into `result-menu.txt`, which
`ports/n3ds/check/src/bin/keys.rs` prints for the same race on a PC. `savetest` has a race that
leaves no record write and remove a file as large as a full `records.toml` at its end, and says
how long that took. A race's block then ends with `sound:` lines: voices alive, `sceSas` time,
late grains, waveforms held and what did not load, and the race thread's time a tick.

A race from the ISO draws only what the circuit's authored visibility sets allow: the sets are
loaded from the track's `.vex` (`oag_mesh::pvs::TrackSets`), and each picture takes the sections
of the craft and of the camera, then the frustum test on the section boxes, as the desktop does
(`oag_raceplay`'s `visibility_sections`). A circuit without sets draws everything, and the
result file says so. The word `nopvs` in `quick.txt` leaves them out, to compare.

A race from the ISO shows the circuit's adverts as the desktop draws them
(`docs/rendering/advert-cards.md`): each billboard slot's model is drawn through its own camera
into a 128 x 128 target in video memory, one for slots that name the same model, on the
scenery's clock (`race/src/cards.rs`). At most one advert is painted a picture, in turn among
those in view whose parts have moved, so a second card in view stands a few pictures behind. A
target not yet painted goes first, and its quads keep the circuit's own texture until it is. The
start gantry's card is painted as before, on its own. An advert's parts are depth tested against
each other; the gantry's card, whose parts lie flat, is not. Of an advert's file only the
vertices are kept. The targets lie at the
top of video memory, the gantry's first and the adverts' below it, inside what `video.rs` leaves
free for them. An advert that gets no target is named in the result file and its quads keep the
circuit's own texture. A circuit that authors no advert slot (03) has the gantry alone.
The result file names each advert and ends with `advert cards painted N times`.
On the PSP-3000 (2026-12-29, silent, all craft in a pack) the adverts take 0.33 ms a picture on
`07_Track` and 0.24 ms on `16_Track`, and the hulls' glow with the boost plume 0.20 ms on both.

A failed allocation appends `oom.txt` with the size wanted and the memory left. The race from
the ISO lets the first race's pictures go before it loads, since a console has no room for
both, so after it SELECT races the ISO again and not the first race.

With a Wipeout Pulse ISO in `ms0:/ISO` and no `quick.txt` (or `front` in it), the program
opens on the disc's own menu, drawn from the desktop's menu list (`race/src/front.rs`). The
race page picks the mode, class, weapons, difficulty, kills and POWER MODE; for Pulse, START
leads through the desktop's `Track Creation` and `Team Selection` (`race/src/front/racebox.rs`),
Back going one page back, and the race then loads from the ISO (`race/src/play.rs`). Pure keeps
team and track as rows of the race page. `Track Creation` lists what the desktop lists for the
circuits on the UMD (the desktop's DLC packs are not mounted). Left and right on `Team Selection`
walk the desktop's livery row without its paint skins: Classic, then the Concept and Zone hulls
the team's loyalty has opened, turning the one picked, which the race then flies. A team step goes
back to Classic, and the pick holds for this run only. START in a race opens the disc's pause
screen (CONTINUE, GAME OPTIONS, RESTART RACE, QUIT RACE; `race/src/pause.rs`), and a finished race shows the
disc's results table and end menu (`race/src/results.rs`). The steps of the walk (menu, loading, race, pause, results) and what each
press does in them are `oag_raceplay::flow`, shared with the 3DS: the results come up as soon
as the race is over, START there advances them like CROSS, and START closes the pause page.
A Wipeout Pure race ends on Pure's own chain of pages instead, the desktop's model and draw code
(`n3ds_drive::pure_results`): Results, All Player Results where more than one craft raced, then
Return to Main Menu, Race again and, after a Single Race, Next Race, which runs the circuit after
this one on the TRACK row. The pages are read off the disc as a Pure race loads and kept, so the
finish reads nothing. A Pure race has no trophy, unlock or Tournament page. Pure's ringed
countdown also draws its Ready and Go words over the rings.

A race load shows the desktop's loading screen as it stands once it has faded in: Pulse its tip
card (picture, title, text, loading word), Pure its frame art, league mark and loading word. The
wave and the bars move, so they are not drawn. `n3ds_drive::loading` decides what is shown on both
consoles and `race/src/front/loading.rs` draws it, into both buffers, before the load begins. A
restart or Race Again shows it only where the pictures load again.

The load between that painting and the first race picture draws nothing: it runs on the main
thread and copies no textures through the GE (the race's are copied into video memory by the
processor once the load is done). The only list around it is the state-only one `gu::Gpu::new()`
sends. A picture that moves during a load is GE work the load does not do today.

Pulse's `RACE CAMPAIGN` opens Grid and Cell Selection off the disc
(`n3ds_drive::campaign`, filled off `records.toml` as the desktop's are). A cell is raced with
what the desktop's launch writes; its results are followed by `EndRace Rewards` (medal and
loyalty) and RETURN TO GRID lands on the cell. A cell asks for its team on `Team Selection`.
Open, not decisions of the port: trophies are not drawn; the
screens have no title ticker or hex glow; the desktop's in-race medal message is not shown. A
Tournament cell runs leg by leg with Next Race; quitting or switching off between legs loses it,
as on the desktop.

On a Pure disc SINGLE PLAYER opens the disc's list chain (`n3ds_drive::pure_campaign`: mode,
class, league or tournament, circuit, team), filled off `records.toml`, and only what the
records open is listed. An event files its medal (judged at `pure_campaign::RUNG`) and its race
ends on the menu; a tournament runs leg by leg with Next Race. Open, not decisions of the port:
the desktop's `Show Unlocks` pages are not shown, and `Team Selection` draws the team list
without the ship, stat bars and description. Opening the chain takes about 5 MB of heap with
33 MB free in the menu.

The RACE page locks what the desktop locks (`n3ds_drive::locks`, the desktop's own gate): a
circuit the records have not opened is listed with the line on what opens it and is not started,
a speed class or team is absent, and a pick that has become
locked falls back to the first open one. A disc whose campaign does not read locks nothing and
says so in the result file.

For a test run (a test build), the word `unlockall` in `quick.txt` turns every lock off, as the desktop's
`--unlock-all` does (`front unlockall` for the menu). A race named there (`race=`, `mode=`)
never passes through the page, so it flies any circuit without it.

The other titles' built-in result table is left with CROSS, as the desktop's is, and says so.

`weapon-mods.txt` beside the program carries the desktop's weapon values
(`convert tuning <image> <file>`, `ports/n3ds/packer`).

A race from the menu adds a block to `result-menu.txt`, which is never emptied: the load's
parts in milliseconds, the first picture, then each lap's figures as the lap ends, so leaving
with HOME loses the running lap at most. A second thread writes the card while the race runs,
and the next block says what that write took.

The screen shows no loader or timing lines unless `quick.txt` starts with a tick count, which
marks a measuring run; the same lines are always in the result files.

Not served: our own AI driver. It needs speed plans, which the PSP takes far too long to work
out, so the menu has no AI DRIVER row and the original's driver flies every race. That one reads
no plan, on the forked circuits (05, 07 and 14) either. A `settings.toml` that names our driver
keeps saying so and races the original's.

Where the folder also holds the converted race, a menu left alone for 15 s runs the recorded
races instead: before them UP and DOWN choose the power and CROSS starts, and left alone for
15 s more the autopilot starts with the choice as it stands.

`records.toml` beside the program keeps the player's best lap and total per circuit, mode and
class, in the desktop's own format, and the Time Trial and Speed Lap HUD chases it. It is written
when a race finishes or is left, with a second copy `records.toml.new`; delete both to reset
(`docs/architecture/persistence.md`, "A port's records file"). Test races and scripted drives
write none. `testrecords` in `quick.txt` files an autopilot's race in `testrecords.toml`
instead, for a test run; nothing in the menu sets it and `records.toml` is left alone.

OPTIONS holds DISPLAY (REAR MARKERS, on Pulse DYNAMIC HUD, and on Pure HUD STYLE), GRAPHICS (CAMERA VIEW, CHASE CAMERA,
and on ADVANCED FIELD OF VIEW and BOOST FOV KICK), AUDIO (MUSIC VOLUME, SFX VOLUME, ANNOUNCER VOLUME, MUSIC
ORDER), CONTROLS (SIDESHIFT, PILOT ASSIST, MENU
BACK), PLAYER NAME, PLAYER TAG (asked on the first launch a
person drives, `docs/ui/player-name.md`) and LANGUAGE, and EXTRAS holds LICENCES. There is no
MASTER VOLUME row: the console has its own volume control, so the master stays at full. SELECT in
a race cycles the camera view
(close, far, internal), as on the desktop; the view pressed is written when the race pauses or
ends. DYNAMIC HUD bends the race display as the desktop's row does (`oag_hud::concave`): the
painter keeps the flat draws that did not change and warps the vertices as it copies them.

The pause screen's GAME OPTIONS opens the OPTIONS rows above, less LANGUAGE (a new language loads
the menu again beside the race; the row can return when that load is small and fast) and POWER MODE
(a device setting). As on the desktop, the volumes and MUSIC ORDER act on the race as it resumes,
and SIDESHIFT, PILOT ASSIST and CAMERA VIEW from the next race or RESTART RACE. CHASE CAMERA and FIELD OF VIEW act on the race as it
resumes; BOOST FOV KICK and HUD STYLE from the next race. Not drawn: the
disc's song picker (no in-race music buttons yet) and PHOTO MODE (no photo mode).

Where a title authors its pause screen (Pure), the pause page is that screen, drawn by the code the
desktop draws it with (`oag_ui_screens::pause`); Pulse's is the front end's list.

LANGUAGE lists what
the desktop offers for the disc and reloads the menu in it, with no restart.
Open: the first-boot language picker (the disc's own screen, which no port runs).

`settings.toml` in the same folder keeps the menu's picks in the desktop's `[race]` and `[ai]`
sections, the OPTIONS rows in `[audio]`, `[controls]` and `language`, the camera view in `[graphics]`, and the POWER MODE as `power`. It is
written as `records.toml` is, in two copies. Without one the POWER MODE is Performance:

| `power` | Processor | Pictures |
| --- | --- | --- |
| `"performance"` | 333 MHz | each at the next blank after it is ready: 60 a second at most |
| `"battery"` | 222 MHz | every second blank: 30 a second |

The race steps 60 times a second in both and comes out the same. Leaving with HOME puts the
processor's clock back to what it was at the start. `result.txt` and `result-iso.txt` name the
choice, the pictures a second, for how many blanks each was shown, and the longest run without
a late one.

`mem.rs` holds the C library's copy, fill and compare for both builds. After a change to it:
`rustc --edition 2021 --test mem.rs -o target/mem && target/mem`.

`race/src/pace.rs` decides how many race steps a picture takes. After a change to it:
`rustc --edition 2024 --test -A dead_code race/src/pace.rs -o target/pace && target/pace`.

### Keeping the race display's list

Tried and left out: keeping the display's list of draws from picture to picture while what it was
laid out from stays. On a real PSP in the middle of a pack it gave 0.5 pictures a second (51.4 to
51.9 on `07_Track`, 53.4 to 53.9 on `16_Track`), too little for a list that can show an old value.

### Alpha tests

A cutout asks for its file's own reference, 0 for Pure's speed pads. Under "greater than 0"
PPSSPP's software renderer drew each of Sol 2's pads as a whole quad, clear texels included;
under "greater than 1" it drew the pad's authored shape, as the desktop does (12_Sol_2, tick
1800). So the test's reference is never below 1. Why the clear texels pass at 0 is not
established, and no real PSP has been checked.

The pads' pale blue on the desktop is the bloom pass, which the PSP does not have.

### Sine and cosine

The PSP has no double, and `libm`'s `sinf`, `cosf` and `sincosf` work in them. The race build
puts `sincos.rs` in front (`libm-sincos.patch`): fixed point, and the same bits. After a change to
it, or with another `libm`, go through every float, once `build-race.sh` has made the copy:

```sh
rustc --edition 2024 -O --cap-lints allow --cfg 'feature="arch"' --test \
  target/libm-psp/src/lib.rs -o target/libm-test && target/libm-test every_float --ignored
```

### Tests over USB

`PSPLINK` (a homebrew of the PSPSDK, in its own folder on the memory stick) starts the program
from a PC and hands it the PC's folder as `host0:`. It needs a test build ("Test words"). `usb.py` drives it, and refuses what is known
to hang the PSP:

```sh
export PSPSH=.../pspsh PSPHOST=.../folder    # the folder `usbhostfs_pc` serves
./usb.py status
./usb.py start test target/mipsel-sony-psp/release/psp-race.EBOOT.PBP front race=07_Track
./usb.py press test down cross wait:2 cross:3 l+r
./usb.py snap shot.bmp
./usb.py stop
```

The games are still read from `ms0:/ISO`. The program takes `host0:/test/` for its own folder, so
reports, records and settings are written on the PC. A `pad.bin` there is read every 30 ms and
added to the buttons (`race/src/remote.rs`): the firmware's 32 button bits, least significant byte
first, then the stick's x and y, 128 at rest. Without the file, or started off the memory stick,
no such thread runs.

What hangs it (PSP-3000, LME 6.61, 2026-12-26), and what to do instead:

| Not this | Because | Instead |
| --- | --- | --- |
| `ldstart` on a `.prx` while `build-race.sh` runs | cargo's file is whole but `fix-prx.py` has not been over it, and `ldstart` never comes back | `usb.py start`, which looks at the sections (`usb.py check`) |
| `ldstart flash0:/kd/sc_sascore.prx` | its first mix waits for the Media Engine for ever | no sound over USB: the program does not try |
| loading the ATRAC3+ decoder for the music | the same wait, in the menu | no music over USB: the program does not try; `usb.py free` ends it in an older build |
| `reset` with `sceSAScore` loaded | the PSP hung in that second, once | `usb.py stop`, which refuses |
| a GE signal (`sceGuSignal` with its callback) in the race's list | the race hung on the first picture, screen black, both of two runs; PPSSPP does not show it | wait with `gu::idle` |
| `modstun` or `kill` on the running program | it stopped at a breakpoint and the link was gone | leave the race by its own menu, then `usb.py stop` |

- A PSP that hangs keeps its USB link, so `lsusb` proves nothing: `usb.py status` asks the shell.
  Only the power switch, held for ten seconds, helps then.
- A race of eight takes some 20 seconds to load, with the menu still on the screen.
- A load that waits on `SceMediaEngineRpcWait` is not a hang yet: `usb.py free` sets the event, and
  the race went on without sound.
- There is no sound because loading the firmware's mixer is either refused (0x80111104) or waits
  for the Media Engine. A run without sound is faster than a player's: compare speed only between
  runs started the same way.
