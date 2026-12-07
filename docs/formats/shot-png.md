# A screenshot's own description (`iTXt` `oag` and `oaGs`)

Maintainer's request, 2026-11-16: every PNG the engine writes of a race carries what is
needed to make the shot again. A bug report about a render is a photo-mode shot, and the file says
which title, race, camera and settings it was and holds the pilot's input stream. **Chosen, not
measured**: nothing here is an original's format. Code: `oag_game::shot_meta` (text and chunks),
`oag_replay::shot` (the `oaGs` payload), `oag_texture::png` (chunk writer and walker),
`oag_raceplay::replay::resimulate` (the re-drive).

Written by photo mode (`~/.local/share/oag/photos/`), `oag-game --race --screenshot`, and a drive
script's `screenshot`. The chunks sit between `IDAT` and `IEND`; a decoder that does not know them
skips them (both are ancillary), and the picture is the ordinary RGBA one.

## Compression

`oag_texture::png` writes through the `png` crate. Photo mode's files are written at
`Compression::Balanced` (`Level::Balanced`, `oag_game::app::session::photo_meta::write_photo_file`).
Every other writer stays at `Compression::Fast`: `--screenshot`, a drive script's `screenshot`, test
captures and asset exports. The extra chunks follow `IDAT`.

Measured 2026-12-01 on one race frame each (Pulse PSP EU and HD, `--race --autopilot --ticks 900
--render-scale 100`), best of five encodes, desktop, load average about 6, release profile;
"stored" is the uncompressed writer this replaced. Every case decoded back to the same
pixels. `optipng -o2` (7.9.1) takes the two 1080p frames to 1.60 MB (Pulse) and 2.53 MB (HD):
a third of raw size is out of this writer's reach on HD (3.18 MB, 2.6 times smaller).

| Frame | Stored | `Fastest` | **`Fast`** | `Balanced` | `High` |
| --- | --- | --- | --- | --- | --- |
| Pulse 1920x1080 | 8.30 MB, 33 ms | 3.03 MB, 9 ms | **2.24 MB, 11 ms** | 1.88 MB, 117 ms | 1.79 MB, 1,102 ms |
| HD 1920x1080 | 8.30 MB, 32 ms | 4.15 MB, 10 ms | **3.18 MB, 12 ms** | 2.94 MB, 143 ms | 2.86 MB, 1,130 ms |
| Pulse 3840x2160 | 33.18 MB, 135 ms | 9.38 MB, 33 ms | **6.92 MB, 42 ms** | 5.55 MB, 415 ms | 5.11 MB, 4,478 ms |
| HD 3840x2160 | 33.18 MB, 140 ms | 13.83 MB, 39 ms | **10.37 MB, 51 ms** | 9.34 MB, 542 ms | 8.95 MB, 5,353 ms |

`Fast` in the debug builds: 25 to 27 ms (1080p) and 96 to 113 ms (4K) under `dev`, 84 to 104 ms
and 278 to 385 ms under `quick`, where the stored writer took 0.48 s and 1.9 s. Writing the file
afterwards fell from 2 to 39 ms to 1 to 4 ms.

A 4K encode is longer than a frame, so **photo mode encodes and writes on a thread of its own**
(`oag_game::photo::writes`): "PHOTO SAVED" is said when the file is there, leaving the game waits
for it, and a name still being written is not given to the next shot. `--screenshot` and a drive
script's `screenshot` write before they go on, which is why they stay at `Fast`.

Photo mode's `Balanced` is 8 to 20% smaller than `Fast` on the frames above and costs 117 to
143 ms at 1080p and 415 to 542 ms at 4K (release), on that thread only. The same eight sizes and
four times came out again on the same four frames at load average 6.5. Leaving the game within
that window waits for it. A phone or the Steam Deck has not been timed.

## The `iTXt` chunk, keyword `oag`

UTF-8, uncompressed, TOML text (`oag-game --png-info FILE` prints it). Sections:

| Section | Holds |
| --- | --- |
| `format` | `1`; the layout of this text |
| `[shot]` | `tick`, `state_hash`, `width`, `height`, `hud` (whether the HUD is in the picture: photo mode's HUD row, written on every shot taken with the mode open, and `false` on a `--no-hud` screenshot; absent means it was drawn), `source` (`photo mode`, `screenshot`, `drive script`), `stream`, and `no_stream_because` when there is none |
| `[title]` | `name`, `serial` (the disc's, which names the pressing), `platform` |
| `[race]` | `track` (the archive entry, never a path), `mode`, `class`, `team`, `seed` |
| `[camera]` | `lens`, `eye`, `forward`, `up`, `fov_deg`: the free lens included. A shot taken outside photo mode (headless `--screenshot`, a drive `screenshot`) writes the camera it was drawn from with `lens = "race"`, which a rebuild places again, so neither `--from-png` nor the viewer imposes it (the viewer stays a replay, with no photo mode); one posed by `--camera-pose` is `lens = "pose"` and is imposed. `fov_deg` is the authored field of the view, before the speed widen the draw adds. `shape`, only on a view that is not a rotation (Wipeout Pure's chase view): a 3x3 map of camera space applied after that view, column by column, which `--camera-shape` takes; the free lens keeps it after it is flown ([photo mode](../ui/photo-mode.md#a-sheared-view)) |
| `[camera.mount]` | written by a **track blur** shot only: how the camera follows its craft, so that each frame of the blur is drawn with it on the craft of its own tick (`oag_raceplay::photo::mount`). `follow` (`craft`: `eye` and `rotation` in the craft's frame, as the `internal` and `close` lenses are; `offset`: the eye relative to the craft in world axes at a world `rotation`, the free lens; `node`: `eye` is the circuit camera node the shot stood on, `rotation` the roll on top of the aim at the craft, the `track` lens), `subject` (the grid slot framed), `eye`, `rotation` (quaternion `x, y, z, w`), `fov_deg`. A ship blur holds the camera, which `[camera]` already gives. A track blur that predates this key, or whose section cannot be used (a rule this build lacks, a rotation that is not one, a field outside `(0, 180)`), is drawn again as one frame, and says which |
| `[picture]` | photo mode's picture controls, written on every photo mode shot, opening values included (a photo without it predates the keys): `exposure`, `saturation`, `speed_blur`, `depth_of_field` with `aperture` and `focus`, and with a motion blur `motion_blur` (`track` or `ship`), `shutter`, and `frames` (the number averaged); the panel's `0..=100` values |
| `[craft]` | position and rotation quaternion of the framed craft |
| `[render]` | the title's render profile as the settings file spells it (scale, MSAA, reconstruction, motion blur, ...) |
| `[gpu]` | adapter, backend, driver, driver info |
| `[[mods]]` | the enabled mods' ids and versions (photo mode) |
| `[build]` | the short commit (baked at build time, `oag_net::GIT_HASH`: check the repository out at it to reproduce), the crate version, and the submodule commits it pins. A tree with uncommitted changes is not marked, and a build made with the hash passed in (`just test-data` bakes `test-data`; a source tarball says `unknown`) names no commit |
| `[reproduce]` | `exact` (`oag-game --from-png`) and `flags`: the `oag-game` command line that draws this race and camera without the stream, in the shape of a compare-page pair's `ours.flags` |

**Nothing private is written**: no player name or tag, no filesystem path (the disc image is a
positional argument and is dropped from a screenshot's recorded command line, as is every other
argument that holds a path). The flags of a photo are synthesised (`--pose` puts the craft at its
position on the track's own heading, so a craft that was not flying along the circuit is only
approximated); the stream is what is exact.

## The `oaGs` chunk

`o` ancillary, `a` private, `G` reserved bit set, `s` safe to copy: a tool that edits the picture
may keep it. Data:

```text
u8 version (1), u64 tick, u64 state hash, then a replay file, raw-deflated
```

All integers little-endian. The replay is [the replay file](replay-file.md) (ADR-0055), cut at the
shot's tick, with no ghost and no pose track: its `HEAD` is the launch request, seed and options, `INPT`
the human slots' inputs to that tick (the AI reproduces itself from the seed), `EVNT` the
between-tick changes, `HASH` the stored hash a second. The hash at the shot's tick is its own field,
because a shot is rarely on a stored one. About 0.6 KB for 400 ticks (the throttle held), 5 to 6 KB
for 1,237 ticks of a pad flown by the AI driver (`bytes/tick` 6.8 in `replay_ground_truth`).

A shot made while photo mode was **rewound** carries the stream to the tick the race on screen
stood at (the rewind holds the run), and the hash of that state; a shot of a race that was not recorded
writes the text alone and says why in `no_stream_because`. A modded race records: the text's
`[[mods]]` carries each module's id, version and SHA-256 and the stream's header names the same
(`oag_replay::header::ModUse`).

## Reading it back

`oag-game --png-info FILE`: the text and a line on the stream.
`oag-game --from-png FILE [--screenshot OUT] [DISC]`: rebuilds the recorded race
(`Options::apply_replay`), drives the recorded inputs to the tick in place of a held button, prints
`from-png: state hash at tick N: MATCH` or `MISMATCH` with both hashes, and draws the frame from the
camera the text names at the file's size. **The disc must be the title's, with the same DLC and
mods**: DLC packs change the race and are not in the text (`resimulate` takes their directories, the
CLI mounts the settings'), and a simulation mod is named in the header with its SHA-256, so the
rebuild runs exactly the listed modules and **refuses by name**, before a tick, a module this
machine lacks or has another build of. The re-render draws the picture controls in `[picture]` (it prints
`from-png: picture controls applied: ...`, from `--picture`, which also sits in `reproduce.flags`), or
for a photo-mode shot without the section prints `no picture controls recorded: the shot predates
them, so it is drawn without any`. Like the mode, it draws none of the game's own motion blur (`--motion-blur` still overrides). **A motion blur shot is drawn from its frames**:
the plan the recorded kind, shutter and frame count make (`oag_raceplay::photo::shot::Plan::of`), as the mode took it, with the
race driven to the tick before the first frame and each frame drawn as the race passes its tick, at the alpha and lens sample the plan gives. A track blur has the camera ride the craft
(`[camera.mount]`), a ship blur holds the camera of the shot's tick. Each frame is read back before the grade, without the HUD, the
frames are averaged in 16 bits a channel and the HUD is drawn once over the average, as the session does (`oag-game`'s `photo::average`). The output says
`from-png: the shot is a track motion blur (...); drawing its frames` and `drew N frames from tick A to tick B`; a title whose photo mode
does not accumulate, a split screen or a track blur with no mount draws the one frame and says so. **A speed blur's ring is settled over the shot's scene**: a speed blur frame (photo mode's, and the redraw's) carries `Frame::settle`, so the ring's history draw makes one draw for each tick since its last (so one a tick in a preview that draws every tick, two at 30 frames a second), at most `oag_post::hd_zoom::SETTLE_PASSES` (16), and all 16 on a ring just built, over the one still scene before the frame is kept (its history weighs at most `0.25` a draw, so it has settled), in the one history pass HD's bloom chain and the borrowed host (Pulse, Pure, 2048) share. A shot and its redraw so need no frames drawn before them (the redraw used to draw 40 frames of its own). Measured on HD (Anulpha Pass, tick 702, 1440x816, the redraw against the saved shot with its HUD on, outside the HUD's footprint: the pixels the HUD row changes, grown by 3):
a track blur 0.08 mean and 0.7 at the 99th percentile of the difference from its frames (11.5 and 75 from the one frame it used to be), a ship blur 0.45 and 2.0
(0.73 and 6.0); the craft a track blur's camera rides keeps 0.90 of its detail against the saved shot's 0.87 and the scenery 0.44 against 0.39 (a plain shot's redraw
differed from it by the HUD's own state alone). A speed blur at 100, mean difference along the two sides where the streak lands (0.25 to 0.70 of the height), the redraw against the saved shot: 0.86 and 0.88 for the first shot of a visit and 0.84 and 0.86 for the second (2.11 and 4.10 with no history; 4.2 and 7.4 for the first shot before the settle). **Two shots of one frozen scene in one visit match**: 0.02 and 0.02 on HD, 0.00 on Pulse, 0.00 on 2048 and on Omega (0.23 and 0.33 on 2048 while its exposure still eased, and 1.9 once its sky was brighter: see the exposure paragraph below, not the ring), where before the settle they were 3.6 and 6.8, 4.6 and 5.3, 3.8 and 7.6. The cause was the scripted drive, which draws few frames while the mode ticks: the ring had drawn its history three times in the whole visit, so the first shot's was one draw over the race's tick-0 buffer and the second's two. A player's preview draws it every tick and settles it; the settle makes the shot independent of that (a ring rebuilt at the shot's native size would start from nothing as well). The second shot of the scripted visit moved 1.05 and 1.32 toward the settled picture. Checked on Pulse (the borrowed host) and 2048 as well as HD (`first_speed_blur_shot` in `crates/game/tests/photo_mode_ground_truth/`); Omega, like 2048, has no ring of its own and photo mode hands every title HD's (`oag_source::title::borrowed_zoom_ring`), so its speed blur runs the same host pass: ported, `first_speed_blur_shot` drives an Omega visit as well. **HD's exposure is the still scene's own** (2026-12-01). HD lerps its adapted luminance
one step a drawn frame (`oag_post::hd_bloom`), and a scripted drive draws two frames before its shot,
so the saved photo kept the grid's luminance while the redraw, which draws one, jumped to the
shot's: 1,757 pixels more than 8 levels apart at tick 401 and 56,724 at tick 6001 (Anulpha Pass,
1440x816, HUD off; the redraw the brighter, mean 67.37 against 66.40 and 60.31 against 58.78). Every
frame under picture controls now jumps (`Chain::settle_again`), in photo mode and in the redraw:
168 and 0 pixels (`photo_mode_ground_truth::replay_png`; the 168 are scattered single pixels on edges, not investigated). A paused preview converged to the same
value in about a second, so the picture a player waits for is unchanged. 2048's `wo_composite` chain adapts the same way and is
settled the same way (`wo_composite::Chain::settle_again`): the first speed blur shot of a visit against the one
after it, left edge 1.88 and right edge 0.98 before, 0.00 and 0.00 after (`first_speed_blur_shot`). Omega's `omega_tonemap`
adapts in a chain of its own and is settled the same way (`omega_tonemap::Chain::settle_again`): **ported**, the same test
on Omega, left edge 1.19 and right edge 1.87 before, 0.00 and 0.00 after. **The re-render draws
the HUD as the shot had it**: a shot that says `hud = false` is drawn with no HUD, track panel or results
board (`--no-hud`, which is also in its `reproduce.flags`); a shot that does not say is drawn with the HUD,
and a photo mode shot that does not say prints so. Photos taken with the row off (the default), redrawn and
compared whole, 1440x816 (2026-11-30): Pulse 111,577 pixels differing before and 247 after, Pure 104,650
and 84 (`photo_mode_ground_truth::replay_png`, which holds fewer than 1,175 pixels apart by more than 8 levels). A photo's re-render turns the visibility sets off, as photo mode does, and draws with the render scale and anti-aliasing of the photo's `[render]` section (at least 100 % and no upscaler) whatever the run's render flags (`docs/ui/photo-mode.md`, "A shot is drawn at the output's size"). **Default mods**: the
mods that ship enabled in a dev checkout (`oag.energy-turbo` among them) run a simulation module, so
the race is MODDED; it records its input and the shot carries the stream and the module hashes.
A shot of an unmodded race, remade in a checkout that has those mods, runs none of them. A shot from Race End
Photo is past the end of the recorded input (the recording stops at the finish) and has no stream
either; its text says so.

## Opening a shot in the viewer

`oag-game --replay-png FILE.png`, or the file dropped on the window over the main menu or an
attract demo, opens the stream in the replay viewer, paused on the shot's tick with the state hash
the shot was taken at checked, and a shot with a `[camera]` that is not the race's own (above) then opens photo mode on that camera:
[replays](../ui/replays.md#a-screenshot-opens-the-viewer). The
viewer rebuilds the race by the session's own loader from the header, so a header must name
everything the race was flown with: **a `--race --screenshot` shot's header now carries
`[options] ai` (the original driver's request, when it flew) and `[setup] track` (the circuit the
load settled on when none was named)**. Shots made before that change open in the viewer only
when the race had no opponents or flew this project's driver on the default circuit; the
headless `--from-png` re-applies the command line's defaults and is unaffected.

## Evidence


- `crates/raceplay/tests/replay_ground_truth.rs`, `a_shot_survives_its_png_and_resimulates`: a
  shot at tick 1,237 (off the hash grid) of a pad-flown race on **Pulse and HD (and Pure, 2048)**
  goes into a PNG, comes back byte for byte, and re-simulates on a race rebuilt from the record alone
  to the same hash; a changed stored hash or a changed input before the shot is a mismatch.
- `crates/game/tests/photo_mode_ground_truth.rs`,
  `a_photo_carries_its_race_and_resimulates_to_the_hash_it_was_taken_at`: two real photo-mode shots
  on Pulse (the throttle held, no autopilot): at the pause (tick 402) and after a rewind (tick 90).
  Both read back and re-simulate to their hashes.
- CLI: `--race --screenshot` on Pulse (700 ticks, throttle held) and HD (900 ticks), then
  `--from-png`: `MATCH` on both, and the re-rendered pixels equal the original's (only the text
  chunk differs, for the flags). Both were made with `OAG_MODS` pointed at an empty directory.
- **A modded race** ([ADR-0091](../architecture/adr/0091-a-modded-race-records-its-inputs-and-its-header-names-the-modules.md)):
  `crates/raceplay/tests/energy_turbo_ground_truth.rs`,
  `a_modded_race_records_its_module_and_its_shot_resimulates_only_with_it`: a Pulse Single Race
  with `oag.energy-turbo` (the pickup given by a recorded event, fire held, the shield spent) shot
  at tick 600 re-simulates with the same module to the shot's hash, is refused naming
  `oag.energy-turbo` with no module, and naming it again for a build whose bytes differ by one
  custom section (same behaviour, other SHA-256); a recording that names no module runs none even
  where one is on offer. Without a disc, `raceplay/src/tests/extension_replay.rs` checks the
  header, the file round trip, a fresh modded race's `Verifier` run, every refusal reason and
  that no ghost is set. CLI on Pulse EU with the default examples on (`--race --mode single_race
  --class venom --give extension --hold cross --ticks 700 --size 640x360 --screenshot`): `--png-info`
  lists two `[[mods]]` with their SHA-256 and `# oaGs: 700 ticks ... state hash
  0x535974fd76a078bb at tick 700`; `--from-png` prints `state hash at tick 700: MATCH`, and the
  pixels equal the original's. With `OAG_MODS` set to an empty directory it exits 1 with
  `--from-png cannot make this shot again: the recording ran oag.energy-turbo
  (ext/energy_turbo.wasm) 1.0.0 and this machine does not load it`. Before the refusal was an error
  the same run drew a frame and printed `the rebuilt race differs before tick 0 (0x37cee5275358245f,
  the shot began at 0x4a450830be533ae8)` and `MISMATCH`: the modules' state is in the hash
  (`RaceSim::state_hash` calls `Extensions::hash_into`: blob, picks, fault tick, pending events).
  An unmodded shot (made with `OAG_MODS` empty) remade where the examples are found: `MATCH`.

## Checked against the other lineage

2048: **ported**, the same capture and photo code writes the chunks, and the raceplay ground truth
runs 2048 (shot at tick 1,237, hash found). Omega: **checked, applies, not run**: same code, and its
racing is incomplete (`omega-status.md`), so no Omega shot was re-simulated.
