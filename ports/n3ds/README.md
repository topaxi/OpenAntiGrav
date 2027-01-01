# Nintendo 3DS prototype

A prototype that answers questions before any backend interface is designed (ADR-0123,
section 3). Its own Cargo workspace: nothing in the main build, gate or release reaches it,
and it is not meant to be merged as it is.

| Folder | What it is |
| --- | --- |
| `scenario/` | the simulation crates on a made-up circuit and the committed determinism scenarios, hashing every tick |
| `host/` | runs the scenario on the desktop |
| `pack/` | the circuit pack's reader and writer: `no_std` + `alloc`, shared sections and one per console |
| `packer/` | host tool: the user's own disc to a pack |
| `app/` | the console programs: `hello`, `sim`, `circuit` |
| `n3ds-sys/` | the system calls in place of devkitARM's `libsysbase`; `check-link.sh` checks each link map |

```sh
# desktop
cargo run --release -p n3ds-host > host.txt
cargo run --release -p n3ds-packer -- <image>:PSP_GAME/USRDIR/Data.wad '<track.vex>' circuit.pack
cargo run --release -p n3ds-packer -- <image>:PSP_GAME/USRDIR/Data.wad '<track.vex>' sky.pack --sky
# console: DEVKITPRO is a devkitPro tree (/opt/devkitpro of `devkitpro/devkitarm:20260610`)
DEVKITPRO=... ./build.sh
```

**A player's build takes no test file.** Every file this page names that asks for something of a test
run (`play`, `shots`, `mode`, `fly`, `still`, `figures`, `autopilot`, `unlockall`, `testrecords`,
`save`, `host`, `mix`, `bench`, `hold.txt` and the rest), the testing build the RomFS data makes of
itself, and the code behind them are compiled in only with the feature `test-words`:

```sh
DEVKITPRO=... ./build.sh --features test-words
```

`just deploy n3ds [ADDRESS]` builds a player's `race.3dsx` and sends it to a console whose Homebrew
Launcher waits for it (Y); without an address it looks for the console on the network. `--skip-build`
sends the last build. Converted game data in `data/n3ds` goes inside, a devkitPro folder in
`data/tools/devkitpro` is found without DEVKITPRO (`scripts/deploy-to-n3ds.sh`). With the data on
the memory card already, `--no-data` sends the program alone.

Such a build says `test words: taken` as it starts. Data in the RomFS or the card is read either
way: a player's build with data built in is a player's build. It writes `records.toml`,
`settings.toml`, `race.txt` (rewritten each start), `races.txt` (a block added at each finish),
`log.txt` (added to all the time, never emptied) and the speed plans in `learned/`.

`sim.3dsx` writes `sdmc:/oag-n3ds/stage2.txt`; lines not starting with `#` must equal the
desktop's.

`circuit.3dsx` reads `circuit.pack` from its RomFS (`ROMFS=<folder> ./build.sh`) or from
`sdmc:/oag-n3ds/`. A holds the camera, L draws without the view test, X without the
visibility sets, START quits. In a test build, a `bench` file beside the pack (a number: units a frame) makes
it fly four laps first and show their figures. A `.3dsx` with a pack inside is game content.

`drive/` is what both console ports keep around the engine's own race (load, menu, HUD,
results, sounds), and `check/` (`n3ds-check`'s tools) holds it against the desktop race.

`race.3dsx` is the game: a menu of mode (Time Trial, Speed Lap, Zone, Single Race,
Eliminator, Head to Head), speed class, weapons and Eliminator kills; for Pulse, START then leads
through `Track Creation` and `Team Selection` as on the desktop, and Back goes one page back
(Pure keeps circuit and team as rows). No race is
loaded while the menu is open: START loads it and leaving it lets it go (`app/src/loaded.rs`). The
program holds no game data. It reads data folders that `convert` writes from your own discs,
from `sdmc:/oag-n3ds/` (or from its RomFS in a test build), and refuses a folder of another
format version.

While a race loads the upper screen holds the desktop's loading screen as it stands once it has
faded in, the same for both eyes (`app/src/loading.rs`; what it shows is `n3ds_drive::loading`'s).
Pulse's tips come off `disc/`; Pure's two pictures and the colours Pulse's card carries down the
taller screen stand in `loading/` beside it. A folder converted before them shows none and says so
in the log.

```sh
cargo build --release -p n3ds-packer
target/release/convert <pulse-psp image> <folder> 16_Track,03_Track Assegai,Feisar VENOM,FLASH
target/release/convert <pure-psp image> <folder> "Vineta K,Modesto Heights" Feisar,AG_Systems VENOM
```

Circuits, teams and classes are the disc's own ids; the first of each is what the menu opens
on. AI DRIVER and AI DIFFICULTY are the desktop's rows. OPTIONS holds DISPLAY (REAR MARKERS, on Pulse DYNAMIC
HUD, and on Pure HUD STYLE), GRAPHICS (CAMERA VIEW, CHASE CAMERA, and on ADVANCED FIELD OF VIEW and BOOST
FOV KICK),
AUDIO (MUSIC VOLUME, SFX VOLUME, ANNOUNCER VOLUME, MUSIC ORDER), CONTROLS (SIDESHIFT, on a New
3DS TRIGGERS, PILOT ASSIST, MENU BACK), PLAYER NAME, PLAYER TAG (asked on the first launch a person drives,
`docs/ui/player-name.md`) and LANGUAGE, and EXTRAS holds LICENCES. There is no MASTER VOLUME row: the console has its own volume control, so the master
stays at full. SELECT in a race cycles the camera view
(close, far, internal), as on the desktop; the view pressed is written when the race pauses or
ends. DYNAMIC HUD bends the race display as the desktop's row does (`oag_hud::concave`).

The menus name the 3DS's own buttons (`n3ds_drive::buttons`): A confirms; B leaves on Pulse and X on
Pure, as the PSP's circle and triangle do (`docs/ui/back-and-help.md`). MENU BACK reads B and X, where
the desktop's reads circle and triangle; the stored value is the desktop's. The other of the two opens
Help, and the footers and prompts follow.

On a New 3DS, ZL and ZR do what the desktop's L2 and R2 do, by the TRIGGERS row (by default the
left and right airbrakes). In a test build (the data built in, and no `play` file beside it) they
are not the triggers: ZR saves the picture on screen (with ZL held, the right eye's top screen
while the 3D slider is up), and ZL held as a race begins runs it silent.
A `play` build that also carries a file `shots` keeps both keys for that too.

`RACE CAMPAIGN` opens Pulse's grids and cells, read off `disc/`, and a confirmed cell is raced
on the RACE page's TEAM with the cell's own circuit, mode, class, laps and weapons. The race ends
on the medal and loyalty pages and `RETURN TO GRID`. A cell whose circuit the folder was not
converted with shows its lock, and a Tournament needs every one of its legs' circuits; convert
every circuit to play the whole campaign. A Tournament runs leg by leg with `Next Race`;
quitting or switching off between legs loses it, as on the desktop. A folder converted before the
campaign or before the alternate hulls has to be converted again: it plays no campaign,
and without the Concept and Zone hulls (about 1.8 MB each for all eight teams) its `Team Selection`
row holds Classic alone.
One converted before the wrecks (about 0.35 MB) keeps a destroyed craft's hull.
Test builds file the autopilot's races to `testrecords.toml` with a `testrecords`
file in the RomFS.
Open: trophies, the desktop's in-race medal message.

On a Pure disc the menu's SINGLE PLAYER opens the disc's list chain (`n3ds_drive::pure_campaign`:
mode, class, league or tournament, circuit, team), filled off `records.toml` as the desktop's
(`docs/formats/pure-campaign.md`). Only what the records open is listed. An event is raced at the
medal rung `pure_campaign::RUNG`, files its medal, and its race ends on the menu. A tournament runs
leg by leg with `Next Race`. `convert` walks every screen of the chain for its art, so a Pure
folder converted before the chain has to be converted again (about 2.6 MB more). After a race
that opened something, the desktop's `Show Unlocks` pages stand over the menu, one per entry
(`n3ds_drive::pure_reveal`, `docs/formats/pure-campaign.md`, "What this build shows"), and are
left with A or START. They are not kept: after a restart they do not come back. An event on a
circuit the folder was not converted with is refused with a line in the log.

The RACE page locks what the desktop locks (`n3ds_drive::locks`, the desktop's own gate): a
circuit the records have not opened is listed with the line on what opens it and is not started,
a speed class or team is absent, and a pick that has become locked falls back to the first open
one. The name and tag prompts name A, B and Y. `convert` always packs the open circuits beside the
ones it is asked for; a folder that still holds none leaves RACEBOX out of the menu and says so
in the log. A folder whose campaign does not read locks nothing and says so there too.

For a test build, a file named `unlockall` in the RomFS root turns every lock off, as the
desktop's `--unlock-all` does, and `convert` then packs only what it is asked for. A race named
by the RomFS `mode`, `fly` or `still` files never passes through the page.

`Track Creation` lists what the desktop lists (a locked circuit dimmed, with its line) and reads the selected
circuit's stills and outline once the cursor rests. Left and right on `Team Selection` walk the
desktop's livery row without its paint skins: Classic, then the Concept and Zone hulls the team's
loyalty has opened (and the folder holds), turning the one picked, which the race then flies. A
team step goes back to Classic, and the pick holds for this run only. A folder
converted before these pages keeps the RACE page's TRACK and TEAM rows and says so once in the
log; convert it again.

LANGUAGE lists the languages the desktop offers for the disc and changes the menu, the pages and
the next race without a restart. `convert` writes `choices-<language>.txt` beside `choices.txt`
for each (about 3 KB in all); a folder converted before has none and offers only the language it
was made in until the disc is converted again.
Open: the first-boot language picker (the disc's own screen, which no port runs).

A data folder is either `sdmc:/oag-n3ds/` itself or a folder directly inside it. With one, the
program starts its game. With several (Pulse and Pure), it opens the desktop's launcher:
right and left choose, A starts, START leaves, the 3D slider sets the depth. Settings, records
and learned speed plans stay at `sdmc:/oag-n3ds/` and are shared. A folder of another format
version is listed and says to convert again. `art.bin` in a folder is the launcher's picture of
its game; a folder converted before has none and is listed without one. The picks of the last
race started from the menu are kept in `sdmc:/oag-n3ds/settings.toml`, in the desktop's `[race]`
and `[ai]` sections, and the OPTIONS rows in `[audio]`, `[controls]`, `[graphics]` and `language`, written as
`records.toml` is, in two copies; a test build neither reads nor writes it.

The steps of the walk (menu, loading, race, pause, results) and what each press does in them
are `oag_raceplay::flow`, shared with the PSP: the results come up as soon as the race is over,
START there advances them like A, and START closes the pause page.

The pause page's tree is built as the race loads and copied at each pause
(`n3ds_drive::shell::PauseTrees`), on both consoles. The pause screen's GAME OPTIONS opens the OPTIONS rows above, less LANGUAGE (a new language loads
the menu again beside the race; the row can return when that load is small and fast). As on the
desktop, the volumes and MUSIC ORDER act on the race as it resumes, and SIDESHIFT, PILOT ASSIST
and CAMERA VIEW from the next race or RESTART RACE. CHASE CAMERA and FIELD OF VIEW act on the race as it
resumes; BOOST FOV KICK and HUD STYLE from the next race. Not drawn: the disc's song picker (no in-race
music buttons yet) and PHOTO MODE (no photo mode).

Where a title authors its pause screen (Pure), the pause page is that screen, drawn by the code the
desktop draws it with (`oag_ui_screens::pause`); Pulse's is the front end's list. The screen is
read off `disc/`, so a folder converted before it was read draws the list until it is converted
again.

A title whose race ends on
Pure's chain shows its own pages (`drive/src/pure_results.rs`), read off `disc/` as the program
starts and kept; `Next Race` runs the folder's next circuit, or the same one where it holds one.

A race with our own driver needs speed plans; one the original's driver flies needs none, on a
forked circuit either, and the converter writes none for it. They are learned on the console
behind `LEARNING THE TRACK` and kept in `sdmc:/oag-n3ds/learned/`, one file per circuit, class,
team, mode and, in a Single Race, weapons choice (every difficulty takes the same one,
`docs/gameplay/ai.md`; the field's size and a mode's laws change what is learned). A file that
does not read, or was learned by another build's simulation or from other circuit or handling
data, is learned again. With no room or no card the race runs without saving. A file of eight
craft is 0.5 to 1.0 MB, one of Head to Head's two a quarter of that, and none is ever removed; 24
circuits, 4 classes and 8 teams in the four combinations of eight craft and Head to Head would be
about 2 to 3 GB.

`same-as-desktop.sh <image>` compares the console's race with `oag-game`'s own by state hash.

## Sound

A race plays the desktop's effects and announcer, mixed by the engine's own fixed-point mixer
(`integer-playhead`) into one stereo `ndsp` channel at 32,728 Hz, four buffers of 512 frames,
on a thread of its own (the New 3DS's second application core; else core 1, else core 0).
The banks are read from `disc/` in the data folder, so a folder converted before sound was
added runs silent and says so in the report lines.

## Music

The converter decodes the disc's menu song and soundtrack, brings them to 32,728 Hz and writes
them as stereo PS-ADPCM to `music/` in the data folder (about 7 MB a song, 110 MB for Pulse).
`OAG_MUSIC_SONGS=<n>` writes only the first `n` songs, for a folder that goes inside a program.
A thread above the race's reads 16 KiB at a time into the mixer's stream
(`drive/src/music.rs`, `oag_audio::MusicStream`), which keeps about 1.7 s. The menu's song loops
behind the menu; a race plays the soundtrack from GO, holds it through pauses and loads, keeps
its place for the next race, and goes on to the next song at the end of one, in the order the
MUSIC ORDER row picks (`oag_sound::playlist`; a change is heard from the next song). A song that cannot
be read is tried for five seconds and then left until another is wanted. A folder without
`music/` races without it and says so. The music's figures follow the `sound:` line of the log.

Each new song of a race brings up the desktop's song line (`oag_raceplay::now_playing`), with the
artist and title the converter writes to `music/names.txt` from the disc. A folder converted
without that file shows no line and says so once; convert the disc again for it.

Measured on a New 3DS, 2026-12-26 (one craft, 2D, 16_Track): 0 frames starved, 0 read errors,
0 underruns over 2,185 buffers; the mixer 709 us a tick with the music, the worst buffer 1,654 us
of the 15,640 a buffer lasts, the race's thread 120 us a tick (worst 1,343); pictures 16.7 ms
mean, none late at tick 789.

Eight craft on a New 3DS, 2026-12-26 (16_Track, one lap a pass of 2,679 ticks, one run each, so
the picture difference is near noise), music against none:

| | music | none |
|---|---|---|
| 2D pictures (a second), late | 2,608 (58.4), 71 | 2,628 (58.9), 51 |
| 3D pictures (a second), late | 1,993 (44.6), 695 | 2,018 (45.2), 673 |
| mixer us a tick on core 2, worst buffer | 1,706, 5,366 | 1,613, 5,069 |
| race thread us a tick | 237 | 227 |

A buffer lasts 15,640 us. 0 underruns, 0 frames starved, 0 read errors over 16,534 buffers.

`ndsp` needs the console's DSP firmware dump (`sdmc:/3ds/dspfirm.cdc`), which this program
does not ship. Without it the race is silent and one line says why.

Left out against the desktop, because only the drawing half of the race works them out: weapon
hits, the leech beam, the HUD message beep, the missile lock warning and the point the Quake
wave has reached.

The log's `sound:` line carries the core, the buffers played, the time the mixer takes, the
underruns and what a tick costs the race's thread. `echo <ticks> > <folder>/mix` in a RomFS
test build writes `mix.wav` instead, which `n3ds-check`'s `mix` tool reproduces on a PC:
`mix <image> <ticks> <track.vex> <team> <class> <out.wav> [rate] [tuning=<weapon-mods.txt>]`.

`soundtest.3dsx` is the cost test of the two ways to mix: 8, 16 and 24 looping voices of the
race banks, through the engine's mixer (ms a tick on its core) and then as the DSP's own
channels (PCM16, a rate and a left and right level each; the time of our calls, and what
feeding the DSP takes from the calling core, read off a fixed loop). The master volume is
zero. It writes to the top screen, `sdmc:/oag-n3ds/soundtest.txt` and the PC link, and ends
with `DONE`. It reads the banks from `disc/`, so build it with `ROMFS=` as `race.3dsx`.
`drive/src/soundtest.rs` decides the voices, rates and levels; `app/src/soundtest.rs` mixes.

### Why the engine's mixer and not the DSP's

Decided 2026-12-25: the engine mixes, and the DSP only plays the finished stereo mix. Measured
on a New 3DS with `soundtest.3dsx`, ms a 60 Hz tick:

| | 8 voices | 16 voices | 24 voices | paid by |
| --- | --- | --- | --- | --- |
| engine's mixer, mean (worst) | 0.90 (1.28) | 1.47 (2.02) | 2.05 (2.57) | core 2 |
| DSP channels, our calls | 0.008 | 0.014 | 0.020 | the calling core |
| DSP channels, feeding the DSP | 0.099 | 0.100 | 0.100 | the calling core |

- Core 2 has no other work here, so the DSP's channels would not make a race or a picture faster.
- The DSP being open costs the calling core 0.097 ms a tick with nothing playing, so either way
  pays it.
- The DSP's channels lack what the engine's mixer does: more than 24 voices, the limiter, the
  fade a stopped voice ends with and the rear low-pass. With the engine's mixer a race sounds as
  on the desktop.

A race on the console agrees (Single Race, `16_Track`, eight craft, weapons on): 1.2 ms a tick
on core 2, worst buffer 3.6 ms, no underruns, and 0.51 ms a tick on the race's own thread for
deciding what plays.

Look at it again if core 2 is needed for something else, or for a console without that core
(the older 3DS), which was not measured.

## Records

`sdmc:/oag-n3ds/records.toml` keeps the player's best lap and total per circuit, mode and class,
in the desktop's own format, and the Time Trial and Speed Lap HUD chases it. It is written when a
race finishes or is left, with a second copy `records.toml.new`; delete both to reset
(`docs/architecture/persistence.md`, "A port's records file"). The testing build, the autopilot's
own lap and the figures pass write none.

Pulse's and Pure's boot notice about saving comes before the menu (`docs/ui/save-notice.md`, "Boot
notice"), until OK, DON'T SHOW AGAIN is taken. A test build, or a run with a test file, skips it unless a file named `notice` is in the
RomFS root.

A slow save shows the game's save icon and a failed one says `SAVE FAILED`, by the desktop's
rules (`docs/ui/save-notice.md`, "The consoles"). For a test, a file named `save` in the RomFS
root takes `saveslow=<ms>`, `savefail` or `savefail=records|settings`, and `savecut=main:<bytes>`
or `savecut=new:<bytes>`, which stops the writing thread half way through a copy.

## Picture for speed

The console may give up faithfulness to the original's picture for performance. Each such change
sits behind a switch, off by default, until it is approved on a still (before, after and the
desktop at the same tick) and a before-and-after profile of the same stretch. A change that leaves
both eyes' pixels identical needs no approval.

The departures that already save time:

| Departure | Desktop | What it saves | What it costs |
| --- | --- | --- | --- |
| Craft farther than 35 units cast their shadow on their own plane, not fitted to the road | every shadow fitted | the shadow step 11.3 to 3.7 ms a frame (emulator, both eyes, 600 ticks) | 1 pixel at ticks 200, 400 and 1500 |
| Textures are 16 bits (RGB565, or RGBA4444 where there is alpha) | 32 bits | about half the texture memory; 32 bits would not fit beside the targets | banding in smooth gradients; no switch |

## The level a texture is read at

The original picks a texture's level by its distance and the texture's own bias
(`docs/ghidra/functions/psp-pulse-usa/mesh-draw.md`, "The per-texture level bias"). The PICA200
cannot: it goes by the direction the picture is squeezed most in, so a floor seen flat fell to its
coarse levels right ahead of the craft and looked blurred. Every circuit and hull texture with
levels is therefore read one level finer than the unit asks (`LEVEL_BIAS` in `app/src/gpu.rs`,
chosen, not measured; the textures' own biases are not used).

## Exhaust and wall sparks

Each craft in view draws its flare and ribbon, and the person's craft its wall sparks, from
the race's own state and vertices (`oag_raceplay::craft_fx`; `drive/src/fx.rs` loads,
`app/src/flame.rs` draws). Laying them out takes a real console 0.7 ms of a driven picture
([figures](../../docs/architecture/console-targets.md#draw-code-per-console)). Not drawn:
opponents', floor and cage sparks; the sparks' points also lack the view shake.

## Speed and weapon pads

The desktop draws them as models of their own; the packer puts them behind the circuit's draws
(`packer/src/pads.rs`), tested against the view by their own bounds alone. A weapon pad takes the
race's ready or cooling colour in place of its vertex colour (`oag_mesh::weapon_pad`), and is
not drawn with weapons off. At the start of 16_Track that is 18 draws and 262 triangles more.

A cutout keeps its file's own alpha test reference. Pure's speed pad texture peaks near a
quarter of full alpha and asks for 0; under a fixed half the 3DS drew no speed pad on any Pure
circuit (`packer/tests/cutout_ground_truth.rs`). Its pale blue on the desktop is the bloom
pass, which neither console has: both show the pad's own grey-blue sheet with white dots, as
the desktop does with BLOOM off (12_Sol_2, tick 1800).

## Weapons

Rockets in flight and laid Mines and Bombs are drawn as models where the race says they stand
(`drive`'s race asks `oag_raceplay`'s `weapon_poses`; `app/src/weapons.rs` draws), moving on the
race's clock and lit by the stand-in light the desktop lights a Pulse weapon with. `convert`
packs them with `--weapon`: a hull whose moving parts go into a `.move` file. A Cannon round is
its own model, its bolt streak and its muzzle flash (`oag_raceplay::cannon_quads`,
`app/src/flame.rs`), and its wall sparks are a particle effect. Flares, smoke, blasts, the
LeachBeam's beam and the shield's shell are drawn too. Not drawn: the
missile lock reticle. A test folder's `fly` file is
`<ticks> [hold] [back] [fire] [fire-held] [fire@<tick>] [absorb@<tick>] [wreck@<tick>]
[give=<weapon>] [arm=<slot>:<weapon>]` (`app/src/race.rs`, `fly_test`). A Cannon fires only while
the trigger is held, so it takes `hold fire-held` and no autopilot; `arm=` gives another craft the
weapon again and again. Its `mode` file names the race it opens on by the MODE
row's word (`single_race` flies eight craft).

## The Quake's road ripple

Pulse's wave lifts the road, its speed pads and its weapon pads in front of the craft that
fired it, by the desktop's own law (`oag_raceplay::quake_ripple`; `drive/src/road.rs` names the
vertices, `app/src/road.rs` moves them in the linear buffer). Which vertices can move comes from
`circuit.ripple`, which `convert` writes for a title whose road ripples (`packer --ripple`);
the packer then merges two such vertices only where every wave lifts them alike. A folder
converted before it leaves the road flat and logs one line. Craft do not ride the wave, and
Pure has none (`docs/gameplay/weapon-lineage.md`).

On 16_Track the map is 297 KB and the pack is the size it was. While a wave is up, a picture
costs about 3.1 ms of CPU in Azahar (1,900 vertices: 1.7 ms of heights, 1.4 ms of writes), and
nothing otherwise. Not measured on a console.

## Hull glow and boost plume

After an absorb the hull glows (Pulse and Pure); during the own LeachBeam it glows too, and a
boosting craft shows its plume (both Pulse's). Who, when, how strong and where the texture has slid to are
`oag_raceplay::craft_glow`'s, shared with the desktop and the PSP; the 3DS only draws. `convert`
writes a `.glow` pack per hull (the covered meshes with the desktop's projection as texture
coordinates) and a `.plume` pack with its texture track in the `.move` file (`app/src/craft.rs`).
A folder converted earlier draws neither and logs one line for each. A test build's `fly` file
takes `force-absorb@<tick>:<slot>` and `force-leach@<tick>:<target>`.

## Hull gloss

The hull's extra pass is drawn as the desktop's: its environment map under the fixed light pair
(`oag_mesh::mesh::shine_pass`), in the race's colour, added. `convert` packs the draws into the
race hull and painted skins where the title wears them (`packer --shine`) and leaves out draws the
texture's alpha weighs, which is every one of Pure's. A folder converted earlier draws none and
logs one line. On 16_Track's grid (tick 229, box 52x48 at 174,135 of 400x240 in both pictures,
Azahar) the lit hull reads 119.4 grey against the desktop's 126.5; the pass adds +10.8 here and
+6.9 on the desktop, a difference not explained.

## Craft lights

Craft are lit by `oag_raceplay::craft_light`, the desktop's and the PSP's rule, read from the
disc's track file: the circuit's ambient and directional lights, the tunnel scale under the
craft and its point and spot lamps, in the vertex shader's four lights (`app/src/light.rs`).

Measured on a New 3DS, 2026-12-28 (16_Track, eight craft, 900 ticks at one tick a picture, the build
before the lamps against the one with them, one run each): picture time 17.6 and 17.7 ms with one
eye, 28.6 and 28.6 ms with both; processor and GPU within 0.1 ms. The lamps cost nothing measurable.

## Billboards

The circuit's boards show their adverts as the desktop draws them: the converter packs each
billboard slot's model and camera (`advert<slot>.pack`, one for slots that name the same model),
and the program draws it into a 128x128 card while one of the circuit's draws that shows it is in
view. Every Pulse advert model moves, so a card in view is redrawn each frame. The start gantry is
the same kind of card on the race's countdown clock. At tick 339 of 16_Track the boards in view are
13 draws and 214 triangles more, and 0.3 ms of processor time in the emulator; a console is not
measured. Each card takes 64 KiB of video memory, computed: its picture and its depth.
Every card drawn in a frame is cleared before that frame's command list runs: one left out keeps
its old depth, which refuses the new picture, and shows what video memory held before.

## Zone, and a circuit with no gantry

Zone flies the disc's Zone environment, which stands no gantry, and its CIRCUIT row lists what
the desktop's does (`oag_raceplay::catalogue::zone`): Pulse's circuits that have a Zone
environment, Pure's own `Zone 1` to `Zone 4`. `choices.txt` names them on `zone` lines.
`convert` takes the Zone circuits among the named ids; where a title keeps them apart from the
race ones (Pure) and none is named, it takes all of them. A folder converted before has no
`zone` lines: it lists the circuits it holds Zone's files of. `convert` packs the environment in
each such circuit's `zone/` folder, with the layout's digits and `ReadyGo` ring in `countdown/`; the program
draws those two where a circuit has no `gantry.pack`, on the desktop's own clock and pass
(`app/src/countdown.rs`): Pulse's digits over the race display, Pure's rings under it with its
`READY...` and `GO!`. A folder converted before has neither: a Zone race says
to convert the disc again.

## The HUD's glow

A speed pad's boost and an absorbed pickup light their bar (`drive/src/glow.rs`): the original's
bloom law over the bar's flat rectangle, worked out on the processor and added as a mesh, since
the port has no bloom. The scene showing through a bar is left out of the sum, so the translucent
energy bar glows less than on the desktop. It is laid only while a bar is lit.

## What the HUD costs

`drive/src/painter.rs` lays the HUD out for the GPU. During a boost each widget is drawn up to
ten times, moved by whole units, so a draw is laid out once, kept while it does not change, and
its copies are moved; the corners go straight into the GPU's buffer. The glow's blur works on
one line of its buffer for each different one. A whole autopilot lap of 16_Track in the emulator,
one picture every two ticks, 3D on (an emulator's processor time, not a console's):

| | Laid out anew each picture | Now |
| --- | --- | --- |
| HUD step, mean | 2.2 ms | 0.9 ms |
| HUD step, mean of the slowest 1 % | 15.2 ms | 3.9 ms |

The picture may not change with it: `cargo run --release -p n3ds-check --bin hud <image>
[ticks] [hold] [give=<weapon>]` runs a race with the HUD laid out as the console does and again
the plain way, each draw by itself and the glow texel by texel, and stops at the first corner,
page or colour that differs. It also lays out the pause list and the result table.

## Seen on the console alone

A vertex shader whose `end` comes right behind an `.end` of an `ifu` does not stop there on a real
New 3DS. The GPU runs on into whatever an earlier program, or an earlier shader, left in its code
memory. What stands there decides the picture: often everything draws, and sometimes only the clear
colour is left, race display and menu included, with the usual draws and triangles counted and the
GPU's time per picture down by more than half. Azahar draws every picture of the same builds.

Confidence 95. One running program swapped its shader on a real console (2026-12-28), the same
instructions each time:

| Behind the last block | Behind `end` | Picture |
| --- | --- | --- |
| `end` | eight `nop` | drawn |
| `end` | nothing sent, so the `nop` before it stay | drawn |
| `end` | eight `mov outpos, 0` | empty |
| `end` | nothing sent, so the `mov` before it stay | empty |
| `nop nop end` | eight `mov outpos, 0` | drawn |
| `nop end` | eight `mov outpos, 0` | drawn |

`picasso` puts a `nop` between two blocks that close together, not between a block and `end`. So
every shader here has a `nop` before its `end`. Sending the shader or the GPU's state again does not
help, since neither clears what stands behind the program.

So a change to `app/shaders/` or to what the port sends the GPU at its start is not done until
pictures of several starts have been taken on a real console, after different programs. A GPU
time that falls by far more than the change explains is an empty picture until one shows
otherwise. The GPU's registers are not to be read back with `GSPGPU_ReadHWRegs` over their whole
range: a build that did froze the console.

## The GPU benchmark

A test build whose RomFS has a `figures` file (ticks a pass, default one lap) flies the same race
once per pass: one eye as raced, then both eyes with one change each. Each pass is a line in `sdmc:/oag-n3ds/race.txt` and on the PC link:

| Pass | Change |
| --- | --- |
| `now` | none |
| `vertex` | a scissor of 8 by 8 pixels, so nearly only vertex work is left |
| `low16` | 16-bit colour and depth targets; not flown, a real New 3DS stops at its first picture (an emulator does not) |
| `early` | the early depth test on opaque draws; not flown, a real New 3DS draws white block-shaped holes in the scenery with it (an emulator does not). For the holes in a menu's ship, see "Holes in a menu's model" |
| `front` | solid draws nearest first |
| `state` | solid draws by material and texture |

With a `trace` file the pass also writes what each picture took to `sdmc:/oag-n3ds/trace.tsv`, a
line a picture; a `step` file (ticks a picture) advances the race by that many each picture,
however long it took, so that two builds draw the same pictures. A `depth` file sets the 3D
slider and with it the pass's eyes.

Only a console can time the GPU; an emulator shows that the passes run and draw right. A
`variant` file (a pass name) holds one change, for comparing stills.

## Holes in a menu's model

On a real New 3DS with the 3D slider up, the turning ship on Pulse's Ship Select showed black
holes with 8 by 8 pixel steps, in the right eye only, changing from picture to picture. With
the slider down the one picture drawn has them too (2026-12-30). In 3D the left eye was clean,
and an emulator shows nothing. The cause is **not known**.

One start drew the page six ways, and three pictures of the right eye were taken of each. All
held 60 pictures a second. GPU time is of the whole page, both eyes:

| Way | Change | Right eye | GPU ms |
| --- | --- | --- | --- |
| A | none | holes | 6.4 |
| B | framebuffer flush, invalidate and early depth clear before the ship | holes | 6.4 |
| C | the far depth written over the eye by a draw before the ship | clean, 3 of 3 | 7.4 |
| D | the ship drawn without a depth test (diagnosis only) | no holes, rear parts show through | 6.4 |
| E | each memory fill its own entry in the GPU's queue | holes | 6.5 |
| F | the three writes and a command list of its own for the second eye | holes | 6.5 |

Two guesses at the cause are refuted by it: that the depth fill of the second eye is lost
because the queue waits for the first fill unit only (E), and that cached depth of the first
eye survives the change of target (B and F).

`Ship::draw` does C (`Gpu::clear_depth`) in every eye, in 2D too, which covers every page
with a turning model: Ship Select, the campaign's team page, Track Select's outline and the
results' medal. With it in, the right eye was photographed on a real New 3DS (2026-12-30): Ship
Select twice, the team page, the gold medal page and a race three times, all without holes. A
race does not call it and never showed the fault in those pictures.
With the slider down Ship Select was seen without holes on the same console, the same day.

In 3D the selected team's ship is drawn through each eye by the desktop's rule and the game's own
pair (`docs/rendering/stereo.md`, "The ship-select craft"); the circuit's outline, the medal and
the page's text stand at screen depth, as there.
