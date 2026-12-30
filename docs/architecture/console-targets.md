# Console targets

`just check-consoles` type-checks the simulation crates and the data crates for two
32-bit consoles rustc already knows. It is part of `check`, `gate-affected` and the gate's
prebuild. No console is chosen: this is what any port would need first, and it promises
none. Nothing links, nothing runs on a device and no console kit is used.

## The targets

| Target | `std` | In the recipe |
| --- | --- | --- |
| `armv7-sony-vita-newlibeabihf` | yes, `-Z build-std=std,panic_abort` | yes |
| `armv6k-nintendo-3ds` | yes, `-Z build-std=std,panic_abort` | yes |
| `aarch64-nintendo-switch-freestanding` | no | no, nothing builds (below) |

## Crates

`oag-records` (the records file, `persistence.md`, "A port's records file") is in the recipe
since 2026-12-25, and was checked for the 3DS and for `mipsel-sony-psp` that day.

Measured 2026-12-23 on `nightly-2026-10-08`. "First blocker" is the first error before
any change.

| Crate | Vita | 3DS | Switch |
| --- | --- | --- | --- |
| `oag-core`, `oag-physics`, `oag-ai`, `oag-weapons`, `oag-race`, `oag-gameplay` | ok | ok | no `std` |
| `oag-vex`, `oag-tables`, `oag-bytes`, `oag-formats`, `oag-rcs`, `oag-pob`, `oag-texture` | ok | ok | no `std` |
| `oag-disc` | ok | ok (was: no `AtomicU64`) | no `std` |
| `oag-assets`, `oag-mesh`, `oag-display` | ok | ok (was: no `AtomicU64`) | no `std` |
| `oag-fx` (effects as data, 2026-12-24) | ok | ok | no `std` |
| `oag-hud`, `oag-mod`, `oag-source`, `oag-trackfile` | not checked: needs a C cross compiler | ok | no `std` |

`oag-hud` reaches `oag-mod` through `oag-ui`. **The console targets `psp` and `horizon`
build stand-ins** in place of the readers a console is never given: SVG icons (`oag-hud`),
track files and own hull files (`oag-trackfile`, `oag-mesh`), mods read from files
(`oag-mod`) and DLC zips (`oag-source`). Each stand-in has the real module's signatures and
refuses with a named error; no test on a PC compiles one, so `check-consoles` is their
guard. None of these targets links a zip reader, so neither port patches `zip`.

`just check-consoles` checks `oag-raceplay` for the 3DS as well, without `view` and with the features
`fx`, `camera`, `hud` and `front`: it calls the stand-ins, so one whose signature falls behind its
other half fails there.

On Vita `zip` is still linked, and **its zstd is C**: the `zstd` feature builds `zstd-sys`,
and the recipe sets `CC_<target>=false`, so those four crates are checked for the 3DS only.

## What 32 bits changed

- ARMv6K has no 64-bit atomic. Byte counts (an indexing pass, the live load view) use
  `oag_thread::counter::Counter64`, an `AtomicU64` where the target has one and a locked
  `u64` where it has not.
- A check does not see `u64 as usize`. Every `u64`/`i64` to `usize` cast that
  `clippy::cast_possible_truncation` lists in the crates above was read for a value that
  can pass 4 GiB. Those that can (large entries of a `.vpk` or a package, whole reads of
  one, a sector count times 2048) saturate to `usize::MAX`, so an oversized read panics
  with a capacity overflow instead of returning less. No 64-bit test can show the
  difference.
- Not fixed: a corrupt or hostile file can still wrap `usize` sums and products of
  header fields on a 32-bit target (the PFSC sector map's `(count + 1) * 8`, a PFS
  directory entry's `at + ent_size` and `at + 16 + name_len`). Casts from `u32` and
  arithmetic in general were not swept.
- The state hasher writes fixed-width integers only, so hashes do not depend on pointer
  width. No 32-bit run has compared them.

## The Switch target

It has no `std`, so it needs every crate `no_std`. That is not done. The size of it:

- **Dependencies first.** `glam` is built with `std` (it has a `libm` feature instead),
  and `thiserror`, `flate2`, `png`, `log`, `serde` and `toml` each need their `std`
  feature turned off or a replacement.
- **Imports.** `#![no_std]` on `oag-tables`, which has no dependencies, gives 437 errors,
  almost all missing `String`, `Vec`, `format!` and `std::` paths that live in `alloc`
  or `core`. That is a mechanical pass, per crate.
- **The rest**, counted over non-test sources of the crates above plus `oag-hud`:

| Crates (each row is their combined count) | `std::` paths needing an OS | `std`-only `f32` method calls |
| --- | --- | --- |
| `oag-core`, `oag-gameplay`, `oag-bytes`, `oag-pob` | 0 | 0 |
| `oag-ai`, `oag-weapons`, `oag-race`, `oag-vex`, `oag-display` | 0 | 57 |
| `oag-physics`, `oag-tables`, `oag-formats` | 5 | 8 |
| `oag-rcs`, `oag-texture` | 9 | 10 |
| `oag-disc` (files, paths, I/O errors) | 83 | 0 |
| `oag-assets` (files, paths) | 47 | 0 |
| `oag-mesh` (mostly `HashMap`) | 103 | 47 |
| `oag-hud` | 4 | 42 |

The counts come from a pattern match, not from a compiler: every `std::` path (a braced
`use` counts each item) in `src/`, without `tests.rs`, inline test modules and comment
lines, is counted as needing an OS when it starts with `fs`, `io`, `path`, `thread`,
`env`, `time`, `process`, `os`, `net`, `ffi::OsStr`, `sync::Mutex`, `OnceLock`,
`LazyLock`, `RwLock`, `mpsc`, `Condvar`, `collections::HashMap` or `HashSet`. The `f32`
column counts `.sqrt(`, `.floor(`, `.ceil(`, `.round(`, `.trunc(`, `.fract(`,
`.rem_euclid(`, `.powi(` and the like, on any receiver.
They say where the work is, not how long it takes. The `f32` calls (`sqrt`, `floor`,
`round`) move to `libm`. `oag-disc` and `oag-assets` are the honest operating-system
boundary: they would need a file system trait of our own.

`-Z build-std=std` was not tried on this target. It is expected to need
`#![feature(restricted_std)]` in every crate, and its pointer width is the host's.

The `any(target_os = "psp", target_os = "horizon")` switches that leave things out of the
two handheld programs also match the Switch (`horizon` too, on aarch64), so a Switch port
has to narrow them.

## The race camera and the air brake flaps

The consoles' programs take the race's camera from the same code as the desktop
(`oag_raceplay::race_camera`, feature `camera`, no GPU crate): the chase spring and its three
views, look back, the field of view with the boost kick, the player's FIELD OF VIEW, BOOST FOV
KICK and CHASE CAMERA rows, and the flaps of every craft. A port calls
`Race::camera_picture` and draws; the camera and flaps move inside `Race::tick`. Like the
desktop, the eye snaps on a respawn only when the simulation counts a jump.

The same code gives the consoles:

- the impact shake on a wall, craft or weapon hit and on the two explosions of the player's craft;
- the static a weapon hit throws over the cockpit view;
- the flight over the grid before the start, skipped by Cross as on the desktop, with the track
  panel over it (`oag_raceplay::track_panel`, placed by `DrawLists::anchored`; its pictures go
  once it has faded). The 3DS converter keeps the flight's camera file
  (`oag_raceplay::load_flight`), since its own races do not read it;
  a data folder converted before that plays no flight and says so;
- the circuit's own camera on the player's wreck, and the spectator behind the end-race panels.

While the camera stands away from the craft (the last three) a port masks its draws by that
camera's own section (`Race::off_craft_section`), not by the craft's. Each console draws the
static's two strips itself; the node, its offsets and its noise are the camera's.

Behind the finished race, the d-pad cuts the spectator while the results table is up
(`Race::spectator_buttons`, `n3ds_drive::results::Board::spectate`): a console has no
`Race End Photo` of its own, where the desktop takes it, and the table takes no d-pad.

Not shared with the consoles: the flights a transit seat or the demo camera flies and the lift a
Quake wave gives the camera.

The PSP draws the flaps of the ISO's hulls only. The converted-folder race behind the `quick.txt`
measuring words, which a player's card has no files for, keeps them shut.

PSP cost, PPSSPP, three eight-craft races (07, 03, 16): the mean work per picture of each is
within 0.02 ms of the build before, and state hashes at tick 1800 are unchanged.

## The voice over the flight

A console hears Pulse's voice-over of the flight from the cue the desktop starts it with
(`IntroCue::Start` and `Stop`, taken by the field), and the music thread streams it as one more
song, played once ahead of the race's (`Data\Sound\PreRaceDialogue\<n>_Track.at3`, mono
ATRAC3+). The PSP reads the clip from the ISO; the 3DS packer writes all 32 to `voice/*.adp`,
18.4 MiB together (16_Track 644 KiB), and a folder without them is silent.

A pause holds it, a skip and the flight's end drop it, and the race's song waits for GO from its
own start. Music volume 0 silences it, as on the desktop, where the voice is on the music bus
(`play_pre_race_voice` in `crates/sound/src/pre_race_voice.rs`). Sound effects and speech volumes do not touch it.

## Collision that moves

Only a track file has it, so a console leaves `oag-raceplay`'s `moving-parts` off: the moving half
of a collision world and the check for one are then not compiled
([moving-collision.md](../physics/moving-collision.md)).

## The toolchain and the skip

`-Z build-std` needs a nightly with `rust-src`. The recipe uses the one
`scripts/build-web.sh` pins (`OAG_CONSOLE_TOOLCHAIN` overrides it) and builds under
`target/consoles`. On a machine without it the recipe prints `check-consoles: SKIPPED`
with the install line and passes. A warm run takes about a second.

CI does not run it yet. A job needs that nightly with the `rust-src` component
(`dtolnay/rust-toolchain` with `components: rust-src`, as `pages.yml` does) and
`just check-consoles`. A job without the toolchain would be green having checked
nothing, so it should also fail on the word `SKIPPED`.

## The 3DS program's system calls

devkitARM links `libsysbase` into every program by default, and we found no licence stated for
it, so the 3DS programs do not link it. Our `ports/n3ds/n3ds-sys` gives what newlib, `libctru`
and `std` ask for: 41 symbols, read off a link with an empty stand-in library in place of
`libsysbase` over the five programs (2026-12-28). The device and descriptor tables, paths and
directory streams are plain Rust with PC tests over a made-up device; time, locks, the thread's
state and exit go to `libctru`'s `__syscall_*`. The crate's `README.md` states what a save
relies on.

- The app's build script passes `app/nosysbase.specs` (an empty `*libgloss` spec), so
  `libsysbase` is never searched and a symbol nothing gives fails the link.
- `ports/n3ds/check-link.sh`, run by `build.sh`, fails when a program's link map names it.
- `race.3dsx` grew from 8,878,420 to 8,886,512 bytes (+8,092) with this change, and the other
  four programs by 6,216 to 8,284 bytes.

## BRIGHTNESS and GAMMA

Neither console offers the two rows: each has a brightness control of its own, and neither
drawing chip can apply a gamma curve in a blend. The 3DS's LCD colour table could, but it is
system state with no documented restore on exit, and the port writes none.

## Draw code per console

The track panel over the flight and the cockpit static have one draw file per
console (`ports/psp/race/src/{panel,cockpit_static}.rs`,
`ports/n3ds/app/src/{panel,cockpit_static}.rs`). The limit is the GPU interface:
the PSP takes GE command lists (`sceGu`), the 3DS takes `citro3d` state and
buffers, and neither runs the desktop's `wgpu`. Layout, timing, wipe and the
view the static shows in are shared code.

Laying the panel out for every picture took a PSP 13 ms of its 16.7 (`psp-model`,
07_Track; two thirds of it the texts, a third the GE's vertices). Only its fade
and its wipe move, so both consoles lay it out once at full alpha
(`n3ds_drive::panel::Laid`), multiply the fade into the vertices' alpha while it
fades, and draw the same vertices again while it stands: 0.3 ms a picture on
average, 1.7 while fading. The display lists of all 8,440 pictures of a flight
and its race are the same but for the vertices' addresses.

On the consoles, 16_Track with its opening flight, one race before and one after on the PSP: 48 to
55 pictures a second in the flight before, a steady 60 after; building a picture 17.2 to 19.5 ms
before, 1.9 to 5.2 after; the lowest free memory 60 KB lower for the kept corners. On a New 3DS in
3D the timer that holds the panel fell from 6.2 to 6.6 ms to 0.0, 2.7 in the second with the fade.

A craft's exhaust ribbon and its shadow are laid with each point once, and the triangles are
corner numbers over them. The 3DS draws both with an index buffer
(`ports/n3ds/drive/src/trail.rs`, `ports/n3ds/app/src/{flame,shadow}.rs`), the PSP the shadow
(`ports/psp/race/src/main.rs`). Both consoles take the shadow from
`oag_mesh::craft_shadow::HullShape`. The PSP also keeps a hull's outline while the hull and the
light stand the same to each other (`Occluder::outline_again`), which 96 of 100 casts of a race on
16_Track do. The triangles, their order and every vertex's bytes are as before, checked against
the old layout on real craft. On a New 3DS the effects' timer of a driven picture fell from 3.1 to
0.7 ms and the shadows' from 1.8 to 0.9. A PSP draws 16_Track with weapons at 53.7 pictures a
second instead of 52.4 and 03_Track at 53.1 instead of 51.9.

## Copies a console keeps

Code or behaviour is copied into a port only where the console leaves no other
way, and each copy has its reason here. A rule is not such a reason: it is
decided in a shared crate and passed to the port
([`renderer-decides-nothing.md`](renderer-decides-nothing.md)).

| Copy | Where | Why it is kept |
| --- | --- | --- |
| Results table stand-in | `ports/n3ds/drive/src/screens.rs` | A finished race has no table where the disc's own end-of-race screens do not load (a converted folder without them, a race from packs). Its time format is the shared one. Logged when shown. |
| Countdown words stand-in | `ports/psp/race/src/main.rs` (`countdown`) | A race has no visible countdown where neither the start gantry nor the disc's HUD countdown loads. |
| Swizzle in place | `ports/psp/race/src/texels.rs` (`into_blocks`) | `oag_formats::swizzle::swizzle` fills a second buffer, and a PSP race load has no memory for one. |
