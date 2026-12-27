# Workspace layout

## Principle

**The simulation must not know that a renderer exists.** It takes an input
snapshot in and emits a state snapshot out. Everything else - drawing, audio,
windowing, file I/O - happens outside it.

This is not architectural taste. It is what makes the simulation testable
without a GPU, deterministic without a scheduler, portable to a host with no
windowing system, and comparable against a trace from the original. Every other
rule here follows from it.

## Vocabulary

Three axes get confused if they share a word, so they do not share one here:

- **title** - Wipeout Pulse, Pure, HD/Fury, 2048. A data axis, per
  [ADR-0022](adr/0022-title-packages.md): tables, never dispatch.
- **console** (also **source**) - PSP, PS2, PS3, Vita. The machine the original
  ran on, and where its assets come from. Deliberately *not* a code axis, per
  [ADR-0004](adr/0004-asset-pipeline.md).
- **host** - Linux, Windows, macOS, and later the handheld and web targets. What
  this reimplementation runs on.

Older pages, and [`goals.md`](../overview/goals.md)'s scope table, use
"platform" for the first two; read them with this distinction in mind.

## Crates that exist

| Crate | Path | Purpose |
| --- | --- | --- |
| `oag-bytes` | `crates/bytes` | A generic byte reading and manipulation library, endian aware; owns the workspace's one `ByteOrder`. |
| `oag-core` | `crates/core` | Deterministic math, fixed-timestep clock, seeded PRNG, state hashing. Depended on by everything. |
| `oag-disc` | `crates/disc` | CHD and raw ISO readers, ISO 9660 walker, console identification. |
| `oag-display` | `crates/display` | The picture's configuration vocabulary, and the grid a source authors in. Extracted from `oag-game` because it was the most-named module in the composition root, and a shared vocabulary living inside one of its own consumers is not shared. |
| `oag-formats` | `crates/formats` | Asset containers, compression, triage, and the GE block swizzle - what every decoder needs before it can start. Split by format family per [ADR-0050](adr/0050-format-crates-split-by-format-family.md). |
| `oag-rcs` | `crates/rcs` | The `RCSMODEL` scene. `rcsmodel` and `rcsmaterial` reference each other, so they are one crate by necessity as well as by subject; `rcsmodel::psp2` stays inside it, because the console is not a code axis. |
| `oag-vex` | `crates/vex` | The `.vex` scene tree and its class-tagged payloads. They are chunks of one tree rather than neighbouring formats, which is why they are one crate. |
| `oag-pob` | `crates/pob` | The `.pob` particle system: the `SYSP` container, emitter tree, channels, modifiers, embedded sprite textures and byte coverage. Split out of `oag-vex` on 2026-10-05: it needs only `oag-formats` and `oag-bytes`, and the `.vex` scene merely names a `.pob` (class `0x3c4`), so neither crate depends on the other. This supersedes the placement ADR-0050 called arguable ("`pob` goes to `oag-vex`"). |
| `oag-texture` | `crates/texture` | Every pixel format the originals ship. Four consoles in one crate deliberately: `gtf` and `gxt` share the same S3TC block maths, so a console cut would run through it. |
| `oag-tables` | `crates/tables` | Every table a title authors as XML, and the tag reader underneath them. The only crate in the workspace with no dependencies at all. |
| `oag-video` | `crates/video` | Video containers - what the originals wrap a bitstream in, cut into the packets a decoder takes. The first crate carved off `oag-formats`, and one whose only workspace dependency is `oag-bytes`. |
| `oag-unity` | `crates/unity` | A generic Unity asset-bundle reader: UnityFS containers (LZMA, LZ4, LZ4HC), SerializedFiles v17 to v23, a typetree-driven value reader and the built-in classes. Knows no game and no title; `check-dependency-rules.py` rule 4 allowlists `oag-bytes` and nothing else, and a game-specific layer sits on top as a separate crate, [ADR-0062](adr/0062-unity-content-is-a-generic-reader-with-a-content-layer-on-top.md). Outside the determinism-bound crates. |
| `oag-schema` | `crates/schema` | The `[toml-schema]` header every TOML file of ours carries: kind and major read from its `location`, refused by name when unknown. Depends on `toml`, `serde`, `thiserror` only; its `validate` feature (the reference TOML Schema validator, a pinned git dependency) is switched on by dev-dependencies alone. Read by `oag-ui`, `oag-raceplay` and `oag-trackfile`. [ADR-0064](adr/0064-project-toml-files-declare-a-toml-schema.md). |
| `oag-bng-import` | `crates/bng-import` | Maps a BallisticNG Workshop track (`.wtrk`, read by `oag-ballisticng`) into `oag_trackfile::Track`: `read`, `header`, `workshop_id` and `choice`, the chosen mapping constants, each labelled chosen, not measured. Depends on `oag-ballisticng`, `oag-unity`, `oag-trackfile`, `oag-vex`, `oag-race` (one constant) and `oag-core`. `oag-raceplay` reaches the Unity layers only through it, behind its off-by-default `ballisticng` feature; `check-dependency-rules.py` lists it in `FORBIDDEN_FOR_GAMEPLAY`. [ADR-0062](adr/0062-unity-content-is-a-generic-reader-with-a-content-layer-on-top.md). |
| `oag-trackfile` | `crates/trackfile` | This project's own custom-track format (glb plus TOML manifest) and the `Track` model every importer and exporter targets. Depends on `oag-vex` for the types, `gltf` (no `image`), `serde_json`, `serde`, `toml`. In the determinism scan; forbidden to gameplay crates. [ADR-0063](adr/0063-the-own-track-format-is-glb-plus-a-toml-manifest.md). |
| `oag-tools` | `crates/tools` | Command line tools: `oag-unpack`, `oag-wad`. |
| `oag-render` | `crates/render` | The wgpu renderer's scene: shadows, the track-ribbon builder, the ghost and loading overlays. Owns no window, so the viewer and the game can each keep their own. Composes `oag-fx-render`, `oag-mesh-render`, `oag-post` and `oag-gpu`; callers import those directly, there are no re-exports. |
| `oag-fx` | `crates/fx` | The visual effects as data: the `.pob` particle player (`psys`) and the collision-spark adapter, the exhaust, mist, clouds, the Leach beam, the screen flash, the cockpit view's hit static, the Cannon's quads and the hull overlays, as state, vertices, textures and blends. Split out of `oag-render` on 2026-10-05; links no `wgpu` since 2026-12-24 ([ADR-0133](adr/0133-a-port-draws-the-engines-data-with-its-own-renderer.md), step C), and is in `just check-consoles`. Depends on `oag-mesh` for the vertex type and the format crates. Nothing gameplay may depend on it. |
| `oag-fx-render` | `crates/fx-render` | The GPU half: one pipeline per effect (`pipeline::desc` and `pipeline::lower`), the uploads, the WESL shaders, mod fragment shaders (`mod_shader`) and the absorb overlay's model. Depends on `oag-fx`, `oag-mesh-render` and `oag-gpu`, never on `oag-render`, so the effects need no camera, shadow or PVS code. No title package (dependency rule 3). |
| `oag-mesh` | `crates/mesh` | The data half of the mesh pipeline: `.vex` and `RCSMODEL` models decoded into one portable vertex and index buffer, the race and orbit cameras' math (`camera`, which the console ports take without a GPU type) and the visibility sets (`pvs`: draw placement, swap pairs, the section and chunk culls) and the 3D eye law (`stereo`), for which it reads `oag-title` and is in `NOT_TITLE_PACKAGES`. Split out of `oag-render` on 2026-10-05; links no `wgpu` and no `oag-gpu` since 2026-12-20 ([ADR-0126](adr/0126-oag-mesh-splits-into-a-data-crate-and-a-gpu-crate.md)), and never depends on `oag-render`, `oag-post` or a title package (dependency rule 3). Its `shine_pass` module holds the CPU half of the hull's extra pass, which `oag-livery` and `oag_render::shine` share. |
| `oag-mesh-render` | `crates/mesh-render` | The GPU half: the pipeline that draws an `oag-mesh` model offscreen or into a surface (`mesh_render`), the headless capture (`capture`), the mesh shaders (WESL, `build.rs`) and every test that draws. Depends on `oag-mesh` and `oag-gpu`, never on `oag-render`, `oag-post` or a title package (dependency rule 3). |
| `oag-post` | `crates/post` | Post-processing between a scene and the surface: bloom (PSP, PS2, HD), the Omega tonemap, motion blur, SMAA, FXAA, FSR 1 and FSR 3, with the FSR 3 jitter sequence. Split out of `oag-render` on 2026-10-05; depends on `oag-gpu` only. |
| `oag-shader-check` | `crates/shader-check` | A build-dependency only: links a crate's WESL, validates every final shader with `naga` (see "Shader validation at build time" below) and holds the WESL modules the render crates share under `shaders/` ([ADR-0060](adr/0060-every-render-crate-shader-is-wesl-with-one-shared-module-set.md)). Depends on `naga` and `wesl`, nothing in the workspace. |
| `oag-gpu` | `crates/gpu` | The little the mesh pipeline's GPU half and the post chain share and neither may own: the scene and velocity target formats, the `perf-probe` instrumentation, GPU timestamp timing and the persisted driver pipeline cache (`driver_cache`, `load-time.md`, "The persisted pipeline cache"; it depends on the `oag-io` leaf). It is what keeps `oag-mesh-render` and `oag-post` from depending on each other. The scene store's curves (`SceneStore`) live in `oag-display`, which `oag-mesh`'s decoders can name without a GPU. |
| `oag-view` | `crates/view` | wgpu asset viewer. The first crate with a window. |
| `oag-assets` | `crates/assets` | Runtime asset access: a WAD read from a path or straight out of a disc image, by index, name or name hash. |
| `oag-trace` | `crates/trace` | Trace capture and comparison against the original. |
| `oag-testdata` | `crates/testdata` | Test-only: locating the user-supplied disc images, and the `OAG_REQUIRE_GAME_DATA` skip contract. |
| `oag-input` | `crates/input` | Input mapping and the per-tick input snapshot. |
| `oag-physics` | `crates/physics` | Ship dynamics and collision. |
| `oag-race` | `crates/race` | Race rules, lap timing, track progress. |
| `oag-ai` | `crates/ai` | Opponent behaviour: a line-following driver that emits ship controls. Depends on `oag-core` and `oag-physics` only. |
| `oag-records` | `crates/records` | What a race leaves behind (`records.toml`): the key, the comparison, the counting, the campaign, loyalty, XP and lifetime tables, parse and `to_text`. Text in, text out, so the desktop and a console port keep the same file ([persistence](persistence.md), "A port's records file"). In `GAMEPLAY_CRATES`: it depends on `oag-core`, `oag-disc`, `oag-race`, `oag-tables` and `oag-title` (the type, never a title package), on no renderer, mixer, input, window or race crate. `oag-raceplay` reads a race into its `Observation`; `oag-game` owns the desktop's file. |
| `oag-weapons` | `crates/weapons` | Pickups, projectiles, blasts, beams, disruption and slowdown: what a craft holds, what it fires and what a hit costs. Simulation code, in `GAMEPLAY_CRATES` and the determinism scan. **Below `oag-gameplay`**: `World` and `Ship` embed its state, and it reaches a craft only through the `oag_weapons::Craft` trait, which `oag_gameplay::Ship` implements. Depends on `oag-core`, `oag-physics`, `oag-race` and `oag-tables`. |
| `oag-gameplay` | `crates/gameplay` | The `World` struct and the input snapshot the simulation consumes. |
| `oag-replay` | `crates/replay` | Replays: the per-slot input stream as the truth, a state hash a second to catch a desync, and a ghost lap's pose track. Created when M7 opened, per [ADR-0055](adr/0055-replays-are-inputs-and-a-ghost-is-poses.md). The `Timeline` that seeks a race by keyframes ([its page](replay-timeline.md)) lives in `oag-raceplay`'s simulation half; this crate holds the event list and the pose-track chunk (`POSE`, `track.rs`) and still knows no race. In `GAMEPLAY_CRATES`: it depends on `oag-core` and `oag-gameplay` and nothing that draws. |
| `oag-audio` | `crates/audio` | The mixer and playback device; see [ADR-0018](adr/0018-audio-mixer-architecture.md). |
| `oag-present` | `crates/present` | The frame between the scene and the glass: `upscale` (blit, FSR/FXAA/SMAA/temporal, grade, screen filter, composite), `drs` (dynamic resolution controller) and `perf` (frame meter, cost breakdown, `SceneStats`). Depends on `oag-display`, `oag-gpu`, `oag-post` and `oag-ui`; the host passes plain data in. Its device-and-`Renderer` composite tests stay in `oag-game`. |
| `oag-livery` | `crates/livery` | Per-slot ship assets for a race: hulls, skins (`ship_skin::apply`), shield shells, boost plumes, engine lights, wrecks, plus `entry`, the archive entry names they come from. Depends on `oag-mesh` and `oag-fx`, not `oag-render` (cut 2026-10-05). The catalogue half of skin selection (`resolve`) stays beside the race load in `oag-raceplay` (`load/skin.rs`) because it reads `catalogue`. |
| `oag-io` | `crates/io` | File I/O helpers for the crates that write the player's files: the atomic write of ADR-0095 (`write`, `write_bytes`, `write_private`: temp file beside the target, fsync, rename). Std only, depends on nothing of this project's, so `oag-game`'s `profile`, and `oag-mod`'s campaign editor reach it. |
| `oag-portmap` | `crates/portmap` | Asks the default gateway to forward one UDP port for a player who hosts an online race: PCP, NAT-PMP and UPnP IGD written on std sockets, a lease renewed while held and removed on drop ([online-lobby.md](../networking/online-lobby.md)). Speaks to the gateway alone and never overwrites an entry somebody else holds. A leaf: depends on nothing of this project's; `netdev` finds the gateway. Only `oag-game` depends on it (rule 6). |
| `oag-install` | `crates/install` | Adding a game file to the games folder: what it costs (size, free space, same volume), then copy or move through a staging folder, handing the staged files to the caller's recogniser before they are renamed into place and the original is removed. A `Source` trait stands for the file so a platform without paths can supply its own. Knows no title or format; `oag-game`'s launcher is the caller ([launcher](../ui/launcher.md), "Adding a game"). |
| `oag-steam` | `crates/steam` | A title as a non-Steam game: finds a Steam install and its accounts, reads and writes the binary `shortcuts.vdf` (whole-file round trip, atomic, refused while Steam runs) and places a shortcut's artwork in the account's `grid` folder. Depends on `oag-io` only and knows no title; `oag-game`'s `steam` module is the one caller ([steam.md](../tools/steam.md)). |
| `oag-thread` | `crates/thread` | A closure on another thread on every target: `std::thread` natively, a Web Worker on the module's shared memory in the browser (`oag_thread::web`). `Task<T>` (polled, never waited on from the page) and `lock` (spins on the page's thread, where a contended lock traps). Below the race load, the music fetch and the audio render loop; depends on nothing of this project's. |
| `oag-avcodec` | `crates/avcodec` | FFmpeg's `libavcodec` built from its release tarball (LGPL, selected decoders) behind a C shim, linked by `oag-music` and `oag-game` on every native target ([ADR-0101](../architecture/adr/0101-libavcodec-decodes-every-disc-codec-in-process.md), [ATRAC3+](../formats/atrac3plus.md)). The `libavcodec` feature is off by default and the crate is empty without it. Depends on no workspace crate; needs `make`, a C toolchain, `tar`/`curl`, NASM on x86-64, and on a Windows host a POSIX shell (`OAG_SH`) too. |
| `oag-mobile` | `crates/mobile` | What a phone needs around the windowed game: the Android app's files directory and event loop (`android`), the iOS container's working directory (`ios`), and `MOBILE`. A library under `oag-game`, which keeps the entry points; no gameplay crate depends on it. [ADR-0065](adr/0065-one-mobile-crate-for-every-phone-os.md). |
| `oag-modhost` | `crates/modhost` | The WebAssembly extension host, optional behind `oag-raceplay`'s and `oag-game`'s `extensions` feature: wasmtime 50 with Cranelift, fuel, NaN canonicalisation, SIMD and threads off, no WASI; checks a module's ABI word (major and layout revision) and its `oag_state_len`, by name; a fresh pooled instance per tick; a trap or a refused reply is a fault. Builds no engine until a module compiles (`engines_created`). Depends on wasmtime and `oag-ext-abi` only; no gameplay crate may depend on it, and `oag-net` does not link it yet (`just check-deps`). [wasm-extensions](wasm-extensions/README.md). |
| `oag-ext-abi` | `crates/ext-abi` | ABI 1 of the WebAssembly extensions, defined once: the I/O buffer's layout, its records (`Craft`, `Event`, `Command`) with their encode and decode, the shared vocabulary (`Slot`, `Weapon`, `Pickup`, `Cue`, `Effect`, `Rgba`) and the layout `REVISION` a unit test folds. `no_std`, no dependencies, no `unsafe`; the host and the guest SDK both compile against it. |
| `oag-ext` | `crates/ext` | The Rust guest SDK a mod's module is built on: `Extension`, `Observation`, `Craft`, `Reply`, `blob!`, `export!` (the exports on wasm32 only), and `test::Race` (feature `test`) to run a mod natively. `no_std`, no `alloc`, on `oag-ext-abi` alone; **no engine crate may depend on it** (`just check-deps`, rule 2). [wasm-extensions](wasm-extensions/README.md). |
| `oag-mod` | `crates/mod` | Mods: a folder, a `.zip` or a `.oagmod` read in place, the `oag-mod.toml` manifest (`schemas/v1/mod.tosd`), the search path, `pack` (writes zstd entries) and the built-in `oag-extras`. Knows no menu and no title; `oag-ui`, `oag-game`, `oag-raceplay` (`race_mods::mounting`) and `oag-net` (`server_mods`) read its files. [ADR-0066](adr/0066-the-menu-is-the-disc-plus-mods.md). |
| `oag-log` | `crates/log` | The binaries' log sink: the terminal as `env_logger` always built it, plus one appended, timestamped file with its own filter, pruned to seven days at startup. Plain data in; knows no game. `oag-game`, `oag-view` and `oag-trace` install it, the last two through `oag_log::tool`. |
| `oag-music` | `crates/music` | Soundtrack reading and decoding: a title's music listing (declared, sniffed or Omega's Wwise states) and the ATRAC3+, ATRAC9, MP3 and Wwise decoders. `oag-sound` opens the source through its `Library` and calls it. |
| `oag-sound` | `crates/sound` | What the game plays: soundtrack selection and the music playlist, the effect banks and cues, HD's authored mix, over the `oag-audio` mixer. Depends on neither `oag-game` nor a title package; the host supplies a `Library` (opens a source as a title, lists disc images) and, per tick, a plain-data `RaceFrame`. `oag-game` keeps `oag_game::sound`, which implements the first and builds the second from a `Race`. |
| `oag-raceplay` | `crates/raceplay` | A race from load to finish line: `race::load`, the front-to-back tick (`Race`, `RaceSim`), the scene it draws, weapon visuals, scenery effects, the replay and ghost glue, what a race mod is and what a load mounts of it (`race_mods::mounting`, shared by the game and the server), plus what a race load reads with them (`catalogue`, `pilots`, `loader_log`, the `scoreboard` table and the track-panel assets). Renderer-coupled, so it sits above `oag-render`, `oag-fx`, `oag-mesh-render`, `oag-mesh`, `oag-sound`, `oag-hud`, `oag-livery` and `oag-present` and below `oag-game`; classified in `NOT_TITLE_PACKAGES`, nothing gameplay-side may depend on it. It reaches nothing in `oag-game`: the host builds the loading screen's `Progress` from `LoadProgress`, and the headless capture path (`oag_game::race_capture`) stays behind because it composites the front end's overlays. |
| `oag-source` | `crates/source` | Finding a title's disc image and opening it as whichever title it is: the image search path (`source`), `title::open_source`, downloadable content (`dlc`), a race's track and craft sources (`pair::SourcePair`) and the derived-cache directories (`cache`). Split out so the boot, `oag-sound`'s host and `oag-raceplay`'s load can all open a source without one depending on another. |
| `oag-hud` | `crates/hud` | The in-race HUD and the sprite sheet: layout model, readouts, draw list. Extracted from `oag-game`; the two wgpu passes (`hud_overlay`, `hud_countdown`) stay behind because they need `oag-game`'s `Renderer`. Classified in `NOT_TITLE_PACKAGES` - it reads titles and depends on `oag-race`, and nothing gameplay-side may depend on it. |
| `oag-ui` | `crates/ui` | The front end: boot movies, menus, the HUD's font, the strings a screen draws. Extracted from `oag-game` the same way `oag-display` was; `oag-game`'s own `render.rs` rasterises the `Draw` list it emits. Classified in `NOT_TITLE_PACKAGES` rather than `GAMEPLAY_CRATES` - menus draw, so it may link a renderer, which is exactly what nothing gameplay-side may ever do. |
| `oag-ui-screens` | `crates/ui-screens` | The front end's individual screens, built on `oag-ui`'s vocabulary: the campaign map and flyer, the end-of-race screens, the garage and track pickers, the name-entry and confirm prompts, the ticker marquee and the track panel. Split out of `oag-ui`, which keeps the lower core (`frontend`, `menu`, `screen`, `language`, `pointer`, `font`) and never depends back on it. Same `NOT_TITLE_PACKAGES` classification. |
| `oag-title` | `crates/title` | The engine-side *types* a title package fills in. Tables, no data. |
| `oag-pulse` | `crates/pulse` | Wipeout Pulse's tables: what that title ships. |
| `oag-pure` | `crates/pure` | Wipeout Pure's tables, in the same shape. |
| `oag-hd` | `crates/hd` | Wipeout HD / Fury's, in the same shape - and the release that forced `ArchiveCandidates::extra`, a *set* of archives all of which mount, because HD ships seven and they do not split by kind. |
| `oag-omega` | `crates/omega` | Wipeout: Omega Collection's, on PS4 - HD's own `PI001` front-end plugin carried forward, off a base package plus a mandatory patch. Racing is out of scope: the patch's `data09.psarc` carries the newest front end (older layers sit in `data00` and `data08`) and no circuits at all. |
| `oag-net` | `crates/net` | Network play: the wire messages (`wire`), a transport of two channel kinds (`link::Link`, an in-process pair and a latency/loss shim), WebTransport over `web-transport-quinn` (`wt`, native only), one race setup for server and client (`race`), the authoritative host (`host`), the predicting client (`client`), and the `oag-server` binary. No gameplay crate depends on it (rule 1). [ADR-0070](adr/0070-the-network-transport-is-webtransport.md). |
| `oag-game` | `crates/game` | The composition root. Boots the front end; see [front-end boot](frontend-boot.md). A thin binary over a library, so the boot sequence can be tested without a GPU. The windowed application (the `Session`/stage state machine, the CLI, the window and the headless runs) is the library's `app` module; `main.rs`, `android.rs` and `web.rs` are one-call entry points. |

## Crates that do not exist yet

Added when their milestone opens, and a new crate lands with a short
`README.md` in its root: what it is for, plus the relations that matter (its
layer, what it must not depend on, its counterpart). Empty placeholder crates
are noise, and a crate created before its shape is understood tends to get the wrong shape.
`oag-net`, reserved here for M8, was created on 2026-10-14 once the transport was
decided ([ADR-0070](adr/0070-the-network-transport-is-webtransport.md)).

| Crate | Milestone | Purpose |
| --- | --- | --- |
| `oag-ui` | M5 | HUD and menus. |

**`oag-weapons` was reserved here for M5 and created on 2026-10-05.** Pickups
and projectiles had landed in `oag-gameplay` on 2026-08-11 because it already
held what they needed, and `oag-gameplay` grew to carry about two thirds weapons
code. The split put them below it: `World` and `Ship` hold a `Projectiles`, a
`Held` and a `Disruption`, so the edge has to run from gameplay to weapons.
The weapons code reached into `Ship` for nine fields, which became the
`oag_weapons::Craft` trait, used generically (never `dyn`) so the arithmetic is
the same instructions as before. The three functions that took a `&mut World`
(`projectile::step`, `slowdown::drain`, `disruption::advance`) now take the
pool and the occupied slice of ships; `oag_raceplay::tick` passes
`&mut world.ships[..world.ship_count as usize]`. `MAX_SHIPS` is defined once in
`oag-weapons`, the lowest crate that needs it, and `oag_gameplay::MAX_SHIPS` is
that constant.

## Shared helpers and the copies that stay

`oag-bytes` owns `ByteOrder`, the `Option` word readers (`u16_at`, `u32_at`,
`u64_at`, `f32_at`, and the fixed-order `le::` / `be::` forms) and `cstr_at`;
`oag_core::math::lerp` is `a + (b - a) * t`. A one-line `lerp` stays local where
sharing it would add a dependency edge for one function: `oag-tables`
(`track_stats.rs` has zero dependencies; `ai_race_stats.rs` uses
`a * (1 - t) + t * b`, which rounds differently, so it must not move), `oag-vex`
(`probes.rs`, `fog.rs`: no `oag-core` edge) and `oag-ui-screens` (`hex.rs`,
`pulse.rs`: no `oag-core` edge).

## Title packages

[ADR-0022](adr/0022-title-packages.md) splits two questions that used to be one.

**"How does this byte stream decode?" is answered by the file, inside
`oag-formats`.** Class-ID tables, header shapes and schema variants are selected
from the artifact's own version word - `vex::classes::{V6, V4, V3}` and the
equivalents for `collision`, `track` and `handling`. The decoder never learns
which title a file came from, and no caller tells it. This is why `oag-formats`
has no dependency on any title crate, and must not grow one: the reverse edge
exists, so a forward edge is a cycle.

**"What does this title ship?" is answered by a title package.** Archive
candidate lists, entry names, name hashes, team lists, HUD and front-end names:
`oag-pulse` and `oag-pure`. `oag-title` holds the types, and deliberately only
for the axes where two corpora have actually been measured - archive candidates,
entry names, handling schema version. Presentation vocabulary stays as plain
constants inside `oag-pulse` until Pure forces its shape.

Title crates are tables, so they depend on `oag-title` and `oag-assets` and
nothing else. That keeps them readable from both sides of the simulation
boundary, and it is why they are listed among the gameplay crates in
`scripts/check-dependency-rules.py` - rule 1 applies to them unchanged.

**Being readable from both sides means the renderer reads them too.**
`oag-render` depends on `oag-pulse` for the tables that say which of Pulse's
textures animate and what the loading wave's numbers are. That is not a breach:
rule 1 forbids gameplay -> render, and this is the reverse edge, which is the
direction a table is meant to be read in.

The simulation's own Pulse constants - the physics literals, the Zone scoring,
the handling scale factors - have their seam defined but have **not** moved into
`oag-pulse`. [ADR-0009](adr/0009-multi-game-fanout.md) item 2 gates second-title
simulation work on M4's exit criterion, and the force law is that milestone's
live blocker. The move is mechanical once it clears, and
`oag_race::zone`'s four numbers are the ones to move first: Pure ships zone mode
too. `Course::START_LINE_OFFSET` was the one exception that could **not** be
filed - at confidence 65 it stood in for a computation nobody had read. That
computation is read now (`Course::START_LINE_ADVANCE`, a literal in Pulse's
`RaceManager_Construct`; [race-progress.md](../ghidra/functions/psp-pulse-usa/race-progress.md)),
so it is the title's; it stays on `Course` because that is the one place able
to apply it, and its doc comment says so.

## Dependency rules

```
                         oag-core
                            |
        +-------------------+--------------------+
        |                   |                    |
    oag-disc            oag-physics          oag-render
        |                oag-ai                  |
   oag-formats          oag-weapons          oag-audio
        |     \           oag-race             oag-input
    oag-assets  oag-title      |                    |
        |         /   \        |                    |
        | oag-pulse oag-pure  |                    |
        |       oag-hd        |                    |
        |         \   /       |                    |
        +----------> oag-gameplay <---------------+
                            |
                        oag-game
```

One edge the sketch leaves out, because drawing it would cross half the tree:
`oag-render` also depends on `oag-pulse`, for the tables described above. It runs
against the arrows, which is the direction a table is read in.

Two rules, both enforceable:

1. **No gameplay crate may depend on `oag-render`, `oag-fx`, `oag-fx-render`, `oag-audio`, `oag-input`,
   `winit` or `wgpu`.** The arrow from `oag-input` goes to `oag-gameplay`, which
   owns the input *snapshot type*; the simulation consumes the snapshot, not the
   input system.
2. **No crate may depend on `oag-game`.** It is the composition root. Its own
   `[[bin]]` depends on its own `[lib]`, which is inside the crate and so does
   not breach this; the library exists purely so the boot sequence is reachable
   from tests.

**wgpu coupling may only shrink** (decided 2026-12-13, ahead of an engine-owned
render interface, proposed in [ADR-0123](adr/0123-the-engine-owns-what-is-drawn-and-wgpu-draws-it.md)). `just check-wgpu-reach` (`scripts/check-wgpu-reach.py`) holds
a frozen count per crate in `BASELINE`. Only the crates with a row (`oag-gpu`,
`oag-render`, `oag-mesh-render`, `oag-fx-render`, `oag-post`, `oag-present`, `oag-raceplay`,
`oag-game`, `oag-view`) may declare a wgpu or `wgpu-*` dependency, never renamed.
Counted, in what a crate ships, with comments and strings dropped: each `wgpu::`
path, each name a `use` takes from wgpu, and each later bare mention of that name
in the file. Tests are counted apart and have no ceiling (since 2026-12-23):
`tests/`, `examples/`, `benches/`, `tests.rs`, `*_tests.rs` and `#[cfg(test)]`
items never run where a second backend would, and counting them stood in the way
of moving code between crates. The check prints their total. A
crate over its row fails, one under it fails until the row is lowered, and a
crate with no row may have none. Glob imports from wgpu, aliases of the crate
and `pub use` of wgpu are refused. `oag-mesh`, the data half of the mesh pipeline, has no row and so a ceiling of zero ([ADR-0126](adr/0126-oag-mesh-splits-into-a-data-crate-and-a-gpu-crate.md)). The count is a proxy: a method call on a wgpu
value adds nothing.

`oag-render` arrived early too, for the same kind of reason: the only 3D renderer
in the repository was inside `oag-view`, and the game needs the same pipeline to
draw a track and a ship. The mesh loader, the wgpu mesh pipeline and its shader,
the track-ribbon builder, the offscreen render-and-readback capture and the
camera maths all moved out of `crates/view` into `crates/render` unchanged; what
stayed behind is the viewer itself - the CLI, the `winit` event loop, the texture
browser and its screenshot path. `oag-render` has **no `winit` dependency** and
never will: a crate that owns a window cannot be shared with a game that owns its
own. Its seam is `mesh_render::build(&device, &queue, &model, format)`, the same
shape `oag-game`'s own front-end renderer already has, so each caller keeps its
surface to itself.

`oag-ai` opened with M5 (2026-08-11) and is the shape the table predicted, with
one thing worth stating because it is what keeps rule 1 cheap: **it depends on
`oag-core` and `oag-physics` and on no asset crate.** A driver takes the line it
follows as a list of world-space points the caller built, not as a decoded track
node, so the controller is tested against a synthetic circle with no disc image,
no `oag-formats` and no GPU. See [ai.md](../gameplay/ai.md).

`oag-assets` and `oag-game` both arrived earlier than the table above expected:
the front end needed asset access and a binary before any of M4 existed.
`oag-assets` has since become the console-normalising registry it was meant to
be - it reads both the PSP and the PS2 asset paths, and per
[ADR-0004](adr/0004-asset-pipeline.md) nothing downstream branches on which. Its
`Layout` candidate resolution is the *mechanism*; the candidate lists themselves
are title data and live in the title crates.

The three older copies of "open a disc image, find a `.wad`, read its
directory, decompress a blob" that used to live in `oag-tools`'s `oag-wad`,
`oag-view`'s asset loader and its mesh loader are gone: all three now go
through `oag_assets::Archive`, which grew a `len()` and a `read_raw()` to cover
what they still needed beyond decoded reads (`oag-wad`'s size summary and its
LZSS-leftover diagnostic). Before/after snapshots of `oag-wad list`, `tags` and
`verify` against both the PSP and PS2 discs came out byte-identical.

Rule 1 is the one that will be under pressure. It is easier to reach for a
texture handle inside physics than to plumb it out. Resisting that is what keeps
headless verification possible.

## The lean race (2026-10-14)

`oag-raceplay` has a default-on **`view`** feature. Off, the crate is the
simulation half of a race and nothing else: `load` reads what the simulation
reads, `Race::start` builds the `RaceSim` and, beside it in `SimRace`, the
`Outcome` a headless host still reads (the results board and its revision, the
slot teams, the seat, the person names, the wreck's end tick, the run
statistics), with no `RaceView` at all, and every tick runs the way
`Race::tick_sim_only` runs one (`Race::draws()` is
`cfg!(feature = "view") && !quiet`). `Outcome` is the same struct in both builds
and, like the speed-plan job beside it, is in neither `RaceSim::state_hash` nor
`Race::snapshot_sim`. `oag-render`, `oag-fx`,
`oag-gpu`, `oag-hud`, `oag-input`, `oag-livery`, `oag-mesh`, `oag-mesh-render`, `oag-post`,
`oag-present`, `oag-sound`, `oag-ui`, `oag-ui-screens`, `wgpu`, `winit` and
`bytemuck` are optional and come only with `view`.

The workspace dependency on `oag-raceplay` is `default-features = false`;
`oag-game` asks for `view`. `oag-net` takes it without, and has a **`client`**
feature (`oag-raceplay/view`) that gates `oag_net::client` and the overlay's
`stats::Collector`: the game turns it on, `oag-server` builds without it, and
`oag-net`'s own tests turn it on through a dev-dependency on the crate itself.
So `cargo build -p oag-net --bin oag-server` links no renderer, window, audio or
UI crate. **Rule 6** of `just check-deps` holds that by running
`cargo tree -p oag-net -e normal` (the package alone: `cargo metadata` unifies
the workspace's features, and `oag-game` turns `view` back on, so a
workspace-wide check cannot see this build), and `just lint` ends with a
`cargo clippy -p oag-net --lib --bins`, the only gate step that compiles
`oag-raceplay` without `view`.

**Craft effects without the view.** A feature **`fx`**, which `view` includes,
adds the data half of every craft's exhaust flame and trail ribbon
(`craft_fx`) and of the player's wall sparks (`wall_sparks`): the race keeps the
state and `Race::tick` advances it (not `Race::tick_sim_only`), a port hands it each nozzle and the hull's spark
locators, and draws the vertices with its own renderer. No `wgpu`, `oag-render`
or `oag-fx-render`; `tests/fx/` asserts one vertex digest under both feature
sets. Sparks on the other craft, the floor, the collision cage and craft pairs
still need `view`: they share `hit_sparks`' pool and gates with every weapon
hit. `just check-consoles` does not build `oag-raceplay` (`zip` and C zstd
through `oag-mod`), so `fx` is type-checked on the host only.

The same feature answers where each weapon model stands (`weapon_poses`: the
matrices of rockets, mines, bombs, shurikens, plasma balls and missile heads),
and the absorb window and boost phase answer in both builds. The poses are the
running tick's, and a port's animation clock is `world.tick / 60`. Detonator's
laid objects and the Cannon's rounds stay in `view`.

**Weapon effects without the view** (`weapon_fx`, feature `fx`). The view and a
race with no view call one law for the projectile flares and laid-charge glows,
the choice and playing of each explosion, the wall bursts, the Bomb's
hemisphere-and-shockwave pool and a fired Shield's shell (`ShipShield`, now
`oag_fx::shield`). A port arms them with `Race::set_weapon_effects` and
`Race::set_shields`, and draws `Race::stage`,
`Race::bomb_blast_draws_seen_from` and `Race::shield_of`. The particle stage has
one generator and the desktop plays more on its stage, so a port gets the same
instances and poses but not the same particle jitter. Left in `view`: the screen
flash, the point lights, the rings, the Plasma's and HD's own blast models, the
second blast of a Pulse Plasma craft hit, the Zone absorb shell and the journal
that replays these for a network client.

**How the split was made.** One tick body, not two: view-only modules are gated at
their `mod` line, the view half of a mixed function at the statement
(`#[cfg(feature = "view")] if self.draws() { .. }`), and `Setup`'s view fields
and the whole of `Loaded` beyond the setup by field. Where the simulation read a
type that lived on the render side, the type moved down, with no re-export:

| Moved | From | To | Why the simulation reads it |
| --- | --- | --- | --- |
| `Cue`, `CueEvent`, `COLLISION_COOLDOWN` | `oag_sound::sfx`, `oag_fx::sparks` | `oag_gameplay::cue` | `RaceSim::cues` and the contact cue's re-arm; what a cue plays as stays in `oag_sound::sfx::CueTables` |
| `ChaseParams`, `Target`, `anchor`, `look_at_point` and the rig's other rigid points | `oag_mesh::camera::chase` | `oag_race::chase_rig` | the lock-on projects through the settled chase rig (`RaceSim::lock_rig`) |
| `teams_for_slots`, `ROSTER_SALT` | `oag_livery::draw` | `oag_race::roster` | each slot's handling follows its team |
| `geometry_is_external` | `oag_mesh::mesh` | `oag_vex::vex` | decides `vex_geometry`, which gates Pulse PSP's track stats and so the finished thrust |
| the `WO Track` parse of `oag_render::track::load` | `oag_render::track` | `oag_vex::track::from_vex` | the AI line every craft flies |

One value the simulation read **off the view** moved to `RaceSim`:
`laid_from_rear`, which moves where a laid Mine or Bomb is dropped. `Sighting`'s lock grid is read without the HUD by
`Sighting::without_view(platform, art)`, the same `Space::of(platform)` and
title art `Sighting::of(hud)` reads. `Spline::tube_frame` (`oag_fx::beam`) is a
view method and is gated rather than moved.

**Measured.** A lean `oag-server` against the full game as a `--net-bot` client:
1,042 confirmed ticks at a 100 ms `--net-shim` with 0 bad hashes (Pulse,
circuit 01), a whole three-lap race at no shim with 6,240 hash checks, 0 bad, no
correction and the board equal to the server's line for line, and 948 ticks of
HD at 100 ms, 0 bad. The tick-0 fingerprint of the previous (full) server and the
lean one agree on Pulse, HD and Omega. A 12-capture `--screenshot` set (Pulse,
HD and Omega, one and two players, ticks 300 and 900) is byte-identical before
and after. Release server, stripped: 14.3 MB before, 9.3 MB after (9.2 MB
static musl); `cargo tree -p oag-net -e normal --prefix none | sort -u`: 454
lines before, 280 after; a clean release build of the server alone (no compiler
cache): 768 CPU-s before, 254 CPU-s after (152 s and 26 s wall at load averages
of 90 and 25-36). The static build is `scripts/build-server-portable.sh musl`
([networking](../networking/README.md), "Running a server on another machine").

**The two setups and the two load phases (2026-11-18).** `Setup` has since split
into `SimSetup`, what `Race::start` builds the simulation from (no field names the
disc, a renderer, audio, a window or the extension host), and `ViewSetup`, what only
the picture and the sound read; a build without `view` has an empty `ViewSetup`.
The compiled simulation modules (`extensions::Prepared`) travel beside them, so
`Race::start(setup, view, modules)` and `Loaded { setup, view, modules, .. }`. `load`
is `load_sim` (`load/sim.rs`, no `cfg`) and then, with `view`, `load_view`
(`load/view.rs`), which reads off what the sim phase read. The sim phase runs its
steps in the old single pass's order and marks a `load::seams::Seam` wherever a view
step stood; the view phase writes its report lines at those seams, so `loader_log`
reads exactly as one pass did. Two lean-build values became the view build's: the
lock-on rig carries the title's chase shear (nothing the rig computes reads it; it
shows in Pure's `RaceSim` Debug text only), and a capture's Zone counters are
`SimSetup::capture_zone`, written at the same statement of `Race::start` in both
builds. The view phase checks, in a debug build, that the HUD's lock grid and law,
the drawn far chase rig and `vex_geometry` equal what the sim phase gave the
simulation.

**The view work the tick calls (2026-11-18).** Every method the tick reaches that does
view work (effects, camera, sparks, exhausts, trails, blasts, shield flashes, HUD
messages, the reticle, the recording and the presentation journal) is a `RaceView`
method, or a `Stage` method where it also reads the recording, the journal or whether
the tick draws (`stage.rs`: `Stage` is the view, the recording and the journal borrowed
apart from `SimRace`, built with `stage!`). Each takes the `SimRace` it reads as an
argument and is called at the statement the old `Race` method or inline view block
stood at; the view statements that stood inline are named hooks in `stage/hooks.rs`.
Cues stay the simulation's output: a view method that raises one takes the tick's queue
as `cues`, lent by `SimRace::lending_cues`, and the two view decisions that raise a cue
(the HUD message boards, the seat's shield edge) return it for the tick to queue.
`before_projectile_step` reads the projectile pool off `World` before the step for the
drawn bounce and blast. No simulation statement moved: the golden hashes, the ADR-0087
restore sweep and a 59-artefact headless set (Pulse PSP, HD and 2048 frames with their
`state_hash`, WAV dumps and a ghost) are identical before and after. Other crates read
the view through `Race::view_state()`, e.g. `race.view_state().camera_position(&race.core)`.

## Which GPU the tests use

Every in-process GPU test but the capture ones below gets its adapter from
`oag_gpu::test_adapter` (`request` for one, `ordered` to walk several), never from
`request_adapter` with defaults: that
takes whichever adapter the driver lists first, which on a machine with an
integrated and a discrete GPU is usually the integrated one that also draws
the desktop. The helper prefers the discrete GPU, and puts the integrated one
first only on Linux when the discrete GPU is a vendor whose driver does not
spill device memory into system memory (NVIDIA) and so runs out of it in the
large HD scene tests. `OAG_TEST_ADAPTER=discrete|integrated|<name substring>`
overrides the choice. The first caller in a process prints the adapter it got
to stderr (`--no-capture`). A machine with no adapter still skips each test as
before.

Two kinds of test do not go through the helper and take the driver's default
adapter, which on a laptop is the discrete GPU: a test that spawns `oag-game`
(the binary's `adapter::choose` asks wgpu for its default pick) and a test that
calls `capture_pixels_from`, `capture_pixels_through` or `capture_from` in `oag-mesh-render`. Those are the
`gpu-vram` test group below.

## Test groups: the `gpu-vram` cap (2026-11-05)

`.config/nextest.toml` puts the tests that open the default GPU in a test group
`gpu-vram` of 4 threads (`max-threads = 4`). A group caps concurrency inside one
nextest run and nothing else: it does not see a second run (the `gate.lock`
covers that) or a game on the desktop.

The 4 is for an 8 GiB card. The test-data runs set it from the free graphics memory, 1 to 6
(`scripts/gpu_vram_cap.py`; `gate-wall-time.md`, "The cap follows the free memory").

**Why.** On a machine whose discrete GPU does not spill device memory into system
memory (this notebook's 8 GiB NVIDIA RTX PRO 2000 on Linux), sixteen test threads
put a dozen games on the GPU together. A full `test-data` run before the group
(`OAG_REQUIRE_GAME_DATA=1`, no `VK_ICD_FILENAMES`, per-process memory sampled
every 0.5 s with `nvidia-smi -q -x`, peak RSS per test from `wait4`) peaked at
**7,782 MiB of 8,151** with 13 processes on the GPU, and five HD scene tests failed
with `wgpu error: Out of Memory` (`hd_weapon_scene_ground_truth` two of its five,
`hd_plasma_ball_ground_truth`, `hd_bomb_blast_ground_truth`,
`hd_behind_glass_frame_ground_truth`). The window of each failure sat at 7,565 to
7,782 MiB. The HD tests are alphabetically adjacent, so nextest starts them
together.

**Per-process peaks** (81 tests held 50 MiB or more, 57 held 300 MiB or more):

| Test | GPU memory |
| --- | --- |
| A spawned game on an HD race (14 tests) | 916 MiB (1,045 for the split and flaps ones) |
| A spawned game on Pulse, Pure or 2048 | 462 to 788 MiB |
| `split_screen_ground_truth::omega_two_views_each_keep_their_picture` | 2,575 MiB (the only outlier) |
| In-process `oag-render::it` tests through `capture_pixels_from` | 73 to 713 MiB |
| In-process tests through `oag_gpu::test_adapter` | up to about 200 MiB (a context is about 2 MiB) |

**The cap.** (8,151 MiB, less the desktop's 160 to 300, less headroom) over the
1,045 MiB of the largest ordinary member is 7; the outlier at 2,575 MiB plus six
more would be 8.8 GiB. At 4 the worst case is 2,575 + 3 x 1,045 = 5.7 GiB plus the
desktop and the few-hundred-MiB in-process tests, which leaves 1.4 GiB. 4 was
chosen over 5 because it costs nothing measurable (below).

**Result**, the same tree, the same command, back to back under the gate lock,
both with the measuring wrapper on (so its overhead is equal):

| Run | Wall | Tests | GPU memory peak | Load (mean of 0.5 s samples) |
| --- | --- | --- | --- | --- |
| no group | 981 s | 10,903 passed, 6 failed | 7,782 MiB, 13 processes of 100 MiB or more | 26.4 |
| `gpu-vram` at 4 | 959 s | 10,909 passed | 4,005 MiB, never more than 4 of 300 MiB or more | 25.5 |

The 22 s is inside the noise of a machine whose load swings 13 to 77, so the
claim is "no cost seen", not "faster". A replay of the first run's per-test
walls through a 16 slot scheduler with and without the cap agrees (948 s without,
947 s at 4, 945 s at 2): the group's 156 tests sum to 1,865 s of the suite's
14,811, so a cap of 4 leaves 466 s of group work spread over a 950 s run, and the
other twelve threads always have other tests to start. The same replay at 24
slots (the desktop) gives 640 s without the cap and at 4, 639 s at 3, 938 s at 2;
at 32 slots 486 s and 485 s at 4, 626 s at 3. The cap would cost wall clock only
if the group were most of the suite: at 4 the group's 466 s is a floor under the
run, so a machine fast enough to finish the rest in under that would feel it.
A third full run on the final tree, without the wrapper: 10,909 passed in 941 s at
load 15 to 12; its only red is `check-test-budget`'s 450 s ceiling, which this
machine always trips.

**The sixth failure is not VRAM.** `campaign_cursor_ground_truth::the_2048_map_reopens_on_the_event_last_started`
exits with `SIGSEGV` (status 139) in the first run with the GPU at 2,700 MiB,
and alone on the idle NVIDIA GPU at 787 MiB in 3 of 8 runs; it passed 7 of 7 on
the Intel ICD. The core dump (`coredumpctl`) shows the crash on the game's
`race-load` thread at an instruction pointer that is not in any mapping
(`SEGV_ACCERR`), while the main thread sits in `libnvidia-eglcore` inside an
`ioctl`. It passed in the second full run, which says nothing about it: a cap
does not touch it. It is open as a bug in the NVIDIA path, not a test-suite
problem.

**RAM needed no group.** The largest test by peak resident size is
`extract_ground_truth::omega::first_circuit_reproduces` at 7.5 GiB; the next are
the other two Omega extraction tests (7.3, 6.7 GiB), two refraction tests
(5.1, 4.4 GiB) and `ai_roll_ground_truth` (3.7 GiB). `MemAvailable` never fell
under 35 GiB of the notebook's 62 across either full run, so no `threads-required`
or RAM group is set. A smaller machine would see the three Omega extraction tests
(21 GiB together) first.

**Scheduling.** A test that holds several of the group's slots (`threads-required`)
starts first, and every test outside the group runs at `nice -n 10`: queued
mid-run, a heavy test stalled the group for half of each member gate
(`gate-wall-time.md`, "A heavy test starves the group").

**Keeping the list exact.** The group is a list of test modules, so
`scripts/check-test-groups.py` (`just check-test-groups`, in the gate, a text scan
with no build) fails when a module in `crates/*/tests/` spawns the game or calls
`capture_pixels_from`/`capture_from` and is not in the group, when a listed
module no longer does, when such a marker sits where the list cannot name it (a
crate without `tests/it*.rs` binaries, an in-crate test module), or when a new
`request_adapter`/`enumerate_adapters` call site appears. A new module is one line
in the override's regex. A test that opens a GPU some other way is not caught; teach the script its
marker (`MARKER`, `OPENERS`) when the sampler shows one. A marker in a comment line does not count;
a module that spawns through another module's helper is one `MARKER` knows by its import
(`net_rejoin_ground_truth::Lab`).

**The group names modules, not tests, on purpose.** A module that mixes spawning tests with others
holds all of them in the group. Over a full `test-data` run of 2026-11-13, the group's tests that
reached no spawn or capture marker summed to 60 CPU-s (74 of 259 tests), against 905 CPU-s for those
that did, and the cap itself showed no wall cost (above). A per-test filter would need the checker
to find markers per test, so it was not built. One scheduler replay of that run's log put the cap at
44 s on 16 slots, but its result depended on the assumed start order; only a start-order trace of a
real run would settle that.

**Measuring it again.** `nextest` wrapper scripts are experimental
(`experimental = ["wrapper-scripts"]` in the config file, not set in the repository):
a wrapper that forks the test command, reads `wait4`'s `ru_maxrss` and writes a
line per test, plus a sampler that walks each `nvidia-smi -q -x` process back to
its wrapper through `/proc/<pid>/stat`, give the numbers above.

## Test thread stacks

A test runs on a 2 MiB thread, and an overflow aborts with no hint which frame did it. No test
asks for a bigger one. `Race` holds its view on the heap so a test can hold several by value;
before that, twelve viewer tests ran on a 16 MiB thread. Frames read off the `oag-raceplay`
library test binary's prologues (bytes, x86-64):

| Function | `quick` | `dev` |
| --- | --- | --- |
| `Timeline::open_within` | 339,112 | 79,576 |
| `Race::start` | 360,696 | 240,056 |
| `Viewer::open` | 140,920 | 76,256 |
| `tests::shared_half::the_text_of_a_snapshot_reads_the_shared_half` | 805,240 | 296,360 |

Headroom, measured with `RUST_MIN_STACK` over the `quick` build with the workspace's unified
features: all 1,695 `oag-raceplay` library tests pass on 1.5 MiB; on 1.25 MiB the `shared_half`
test above aborts, and on 1 MiB the viewer, photo-rewind and correction tests join it. A new
test or a wider `Race` has about 0.5 MiB left. The player builds are covered apart:
[`android.md`](../tools/android.md#the-stack) and [`web.md`](../tools/web.md#the-pages-stack),
each with a build-time frame check. The test binaries have none:
the headroom above is the record, and an abort with no assertion output is the symptom to read it by.

## The race load's thread stack

The menus load a race on the `race-load` thread (`oag_raceplay::LoadWorker`). Natively it
is spawned with `oag_thread::BIG_STACK` (16 MiB, `Task::spawn_big`); in the browser its
worker has the 8 MiB `web/worker.js` sets. `race-build`, which builds the scene, already
had 16 MiB.

Peak stack of `race-load` (touched pages from the top of the thread's mapping, 2026-12-22,
Linux x86-64, one run per case: the first 2048 campaign event, HD and Fury events of 2048
with the packs, a 2048 Racebox with an HD craft, HD campaign and Racebox, Pulse PSP and
PS2, Pure and Omega Racebox). Before is the default 2 MiB stack, measured with
`RUST_MIN_STACK` raised so nothing aborted:

| Profile | Before (KiB) | After (KiB) |
| --- | --- | --- |
| `dist` | 868-992 | 460-472 |
| `release` | 1000-1008 | 464-468 |
| `dev` | 1016 | 484-488 |
| `quick` | 2328-2348 | 812-836 |

So no shipped profile overflowed the 2 MiB default (at most half used), and `quick`
overflowed it on every title. A `release` build capped at 960 KiB aborted in `race-load`
and ran at 1,100 KiB, which agrees with the page count. Not measured: AArch64 (Android,
macOS), Windows, and the web worker.

The depth was copies, not one large frame. `Loaded` is about 62 KB and `load_view`,
`load_resolved`, `load_event` and the thread's closures each held it by value
(`release` frames before: 262, 176, 164, 168 and 163 KiB; `LoadWorker::join` 159 KiB on
the frame thread). The load now hands it up in a `Box` (`load::load_boxed`,
`load_event_boxed`). The largest frames left in `release` are `Race::start` (295 KiB,
reached on `race-load` only on a forked circuit, for the speed plans), `load_view`
(262 KiB, it assembles the whole view half) and the worker's closure (90 KiB).

Other threads that load: the `--race` and `--screenshot` routes load on the main thread
(8 MiB on Linux, macOS and the MSVC build, which asks for it in `crates/game/build.rs`;
2 MiB `android_main` on Android), where the whole process peaked at 0.8 MiB (`--dry-run`,
`dist`) and 1.1 MiB (`--screenshot`). `oag-server` loads the simulation half on its main
thread and ships for Linux only; its stack mapping read 436 KiB after the load (`dev`).

Two more threads start a race and keep the 2 MiB default, both measured in `quick` with
their ground truths: `lan-host` (the simulation half and `Race::start` of a game hosting a
LAN race, `net_ground_truth`) peaked at 620 KiB, and `oag-timeline` (the replay viewer's
pass, `replay_timeline_ground_truth`) at 968 KiB.

The boxing and the thread's size cost no load time: twelve alternating headless `--race
--dry-run` runs each on 2048 Event 1, HD and Pulse (`dist`, load average 22 to 30) gave
minimum wall times of 0.990/0.976, 0.727/0.719 and 0.295/0.309 s before/after, and
1,800-tick autopilot traces of the three are byte-identical.

**Guard.** `oag_testdata::stack::within_load_stack_budget` runs a load on a 768 KiB
stack, 37.5 % of the 2 MiB default. Three ground-truth tests that load anyway go through
it (`vita_2048_hud_event`, with its forked circuit's `Race::start`, `hd_record_target`,
`own_shield`: 2048, HD, Pulse), so
`just test-data` aborts with `thread 'load-stack-budget-768-KiB' has overflowed its stack`
when the load grows back. It covers `load` and `load_event` without a `TextureSink`, in
the `dev` profile; `quick` frames do not fit it. It guards the depth, not the thread's size:
taking `spawn_big` away again fails nothing, because after the boxing even `quick` fits
2 MiB.

## Gameplay state

A single `World` struct of plain data, with fixed-size arrays. No ECS. See
[ADR-0003](adr/0003-no-ecs.md).

```rust
// Illustrative, not yet implemented.
struct World {
    tick: u64,
    rng: Rng,
    ships: [Ship; MAX_SHIPS],
    ship_count: u8,
    projectiles: [Projectile; MAX_PROJECTILES],
    race: RaceState,
}
```

A race has at most eight ships and a bounded number of projectiles. An ECS would
add a scheduler whose ordering is a determinism hazard, and archetype storage
that is harder to snapshot, in exchange for flexibility this problem does not
need.

Snapshotting the whole world is one `memcpy`-shaped operation, which is what
makes replays and golden tests straightforward.

## Naming

- Crate names are `oag-*`; directories under `crates/` drop the prefix.
- Nothing is published to crates.io, so the prefix exists for readability rather
  than to claim names.
- Binaries are `oag-*` too, so they are recognisable in a `$PATH`.
- The engine carries no Remix names; RACE REMIX is the official mod `oag.remix`. ADR-0034, 0035 and 0082 cite the
  old spellings: `oag_source::remix::Remix` is `oag_source::pair::SourcePair`, `oag_game::remix` is
  `oag_game::title_lists`, the session's `remix_menu` is `session::queries`, and
  `SpeedClasses::remix_only` / `is_offered_outside_remix` are `union_only` / `is_offered_on_race_page`.

## Build profiles

`[profile.dev.package."*"]` sets `opt-level = 2` for dependencies. Behavioural
verification runs the simulation for many thousands of ticks; a fully
unoptimised build makes that loop too slow to iterate on, while keeping our own
crates unoptimised preserves debuggability.

### `package."*"` does not reach a workspace member

The glob matches **dependencies only**. From 62b4c44 (2026-07-26), where the
override was introduced, until this change, that made the paragraph above false
of the crates it was written for: `oag-physics` and `oag-core` carry
the sim loop, `oag-formats` and `oag-disc` carry the decoders, and all four
compiled at `opt-level = 0` in every `cargo build`, `cargo run` and `cargo test`.
Only the third-party crates around them were optimised.

Verified rather than assumed, in a two-member scratch workspace: with
`[profile.dev.package."*"] opt-level = 2` and nothing else, `cargo build -v`
passes **no** `-C opt-level` flag to either member. Adding
`[profile.dev.package.<member>]` does apply it, to the lib and to the `--test`
harness alike.

So the crates carrying the heavy loops are named one by one in `Cargo.toml`. The
split is by what the loop is, not by crate ownership:

| optimised | left at `opt-level = 0` |
| --- | --- |
| `oag-core`, `oag-physics`, `oag-ai`, `oag-race`, `oag-weapons`, `oag-gameplay` - the sim, driven for thousands of ticks per behavioural test; `oag-raceplay` (the whole `race/` tick, formerly in `oag-game`, which keeps its own entry for the capture loop) and `oag-render` (the particle systems it steps), added 2026-10-01 (`oag-fx`, `oag-mesh` and `oag-post`, split out of it on 2026-10-05, carry the same entry, as does `oag-fx-render`) - see [the gate-speed section](#the-race-itself-was-the-unoptimised-cost-2026-10-01) | `oag-view`, `oag-input` |
| `oag-bytes`, `oag-disc`, `oag-formats`, `oag-assets` - every per-field byte read (`u32_at` and kin, added 2026-11-22, see "The byte readers at opt-level 0"), LZSS, the GS and GE texture swizzles, the `.vex` node walk, and the sector-at-a-time read under them; `oag-video` - demuxing a whole movie a packet at a time; `oag-tables` - a character-at-a-time XML walk over every row on the disc; `oag-texture` - per-texel palette and block-codec loops; `oag-vex` - the node walk over a whole circuit; `oag-pob` - every particle system on a disc parsed and its bytes claimed; `oag-rcs` - the RCSMODEL geometry and material walk; `oag-unity` - the LZMA and LZ4 block decodes and a typetree walk over every object of a Unity bundle; `oag-audio`, `oag-music`, `oag-sound` - the mixer, the ATRAC3+/ATRAC9/MP3/Wwise decodes and the soundtrack's segment mixing, per-sample loops over whole songs; `oag-livery` and `oag-trackfile` - every race's hulls and skins, and every circuit's track file written and read back (all five added 2026-11-06, see "Test-data suite measurements") | `oag-title`, `oag-pulse`, `oag-pure`, `oag-hd`, `oag-trace`, `oag-tools` |

The right-hand column is where a debugger actually gets pointed, so it keeps the
debuggability the paragraph above is about.

Measured on `just test-data`, 16 cores, 2,323 tests, all images present, warm
page cache, three full runs of the identical tree:

| | wall | test phase | CPU | cores busy | `difficulty_ground_truth` |
| --- | --- | --- | --- | --- | --- |
| before | 11:27 | 686s | 3,253s | 4.1 of 16 | 600s |
| `opt-level` only | 6:35 | 393s | 1,586s | 4.1 of 16 | 149s |
| + `nextest.toml` ordering | **3:17** | **196s** | 1,508s | 7.9 of 16 | 69s |

The `opt-level` half is the CPU saving - it halves the work. The ordering half
spends what is left on more cores at once, and buys almost as much wall clock
again without making anything faster. Both are needed; neither is most of it.

The four `matches_the_committed_reference` determinism tests - `oag-core`,
`oag-ai`, `oag-weapons`, `oag-gameplay`, `oag-physics` - pass unchanged at `opt-level = 2`,
which is the check that matters before touching this: see
[determinism](determinism.md).

`just scripted-sim` - the loop the paragraph at the top of this section is
actually about, and a `cargo run` rather than a test - goes from **2.20s to
0.96s** on the whole-lap scenario, prebuilt both times so the figure is the run
and not the compile.

### It costs nothing at build time, which is not what you would guess

The obvious objection is that `just test`'s inner loop pays for this. Measured,
it does not. Touching `crates/core/src/lib.rs` - the worst case, since
everything depends on it - and rebuilding every test binary, three runs each way
after a warm-up run to settle the fingerprints:

| | rebuild after touching `oag-core` |
| --- | --- |
| `opt-level = 0` | 26.3s, 27.2s, 31.2s |
| `opt-level = 2` | 21.6s, 23.1s, 23.8s |

If anything it is *faster*, though the gap is close enough to machine noise that
the honest claim is only "no penalty". Either way there is no build-time reason
to prefer `opt-level = 1` here, which is the compromise this table was measured
to test.

### The suite is tail-bound, so ordering is worth as much as speed

1,508s of work over 16 cores would finish in about 95s. The gap is shape, not
throughput: a dozen ground-truth tests take minutes and the other ~2,300 take
milliseconds, so in the default order the run *ends* with a few multi-minute
tests alone on an idle machine. `.config/nextest.toml` gives the ground-truth
binaries a scheduling priority, so they start first and the cheap tests fill in
around them.

The floor under that is one test: `oag-game::ps2_source_ground_truth`'s
`an_uncapped_transcode_still_reports_a_total_to_divide_by` transcodes 950 frames
of the PS2 intro, and its `refresh: true` is load-bearing - the assertion is
about the progress a *transcode* reports, so a cache hit would report nothing.
It took 117s alone and 135s scheduled first, and **189s** when the suite was
re-measured on 2026-09-09 with no change to the test. Nothing above gets `just
test-data` much below that, which is why it carries the highest priority in that
file: it has to start at t=0 or it *is* the tail.

### Ordering stops paying once one test is the whole tail

Re-measured 2026-09-09, same machine, same 16 cores:

| | 2026-08-17 | 2026-09-09 | after the split | after the shared image |
| --- | --- | --- | --- | --- |
| tests | 2,323 | 4,101 | 4,114 | 4,114 |
| test phase wall | 196s | **587s** | 379s | **344s** |
| test CPU | 1,508s | 3,143s | 3,728s | |
| cores busy | 7.9 of 16 | **5.35 of 16** | 9.8 of 16 | |
| slowest single test | | **525s** | 321s | **184s** |

**CPU went up, deliberately.** Splitting a chained comparison into its pairwise
links measures each interior tier twice, which is where most of that 585s came
from. It is the trade the whole section is about: on a machine running at 5.35
of 16 cores, wall clock is what the gate costs and idle cores are free.

Nothing in `.config/nextest.toml` had rotted - `binary(~ground_truth)` still
caught every expensive test. **The schedule was already near-optimal and it did
not matter**, because only **62s** of that 587s run was not overlapped with a
single test. `ai_roll_ground_truth`'s `a_full_grid_still_rolls_and_a_higher_tier_rolls_no_less`
landed on 2026-09-06 measuring **525s**, which is 89% of the whole wall clock.

That is the shape to recognise: past a point, a scheduling priority has nothing
left to overlap and the only thing that moves is the slowest test itself.

### The unit of parallelism is the test, so a matrix must be tests

Every one of the tail's tests was a matrix - N circuits by M tiers by K seeds -
in nested `for` loops inside one `#[test]`. `cargo nextest` runs each test in its
own process and parallelises across *tests*, so each of those ran on one core
with fifteen idle beside it. Making the matrix the test axis costs nothing and
the assertions come along, given a split chosen to fit them:

| test | was | is | split on | why the assertion survives |
| --- | --- | --- | --- | --- |
| `ai_roll` full grid | 525s | **114s** | seed x adjacent tier pair | each seed is separately monotone (its own table says so); a chain is its pairwise links |
| `ram` clearance + outcome | 226s + 206s | **116s** | *merged*, not split | both ran the same 40-race sweep in separate processes; the ratio bound needs the sample whole |
| `stall_rescue` | 158s | **61s** | difficulty | `max` over a partition is `max` over the whole |
| `spawn_heading` HD | 147s | **81s** | forward vs reversed | both constants are grouped by direction, so the ordered `assert_eq!` filters exactly |
| `spawn_heading` sources | 106s | **37s** | source image | each source's count and stale list are its own |
| `hd_trackwall` grid | 155s | **29s** | archive | the claim is per circuit, and the archive is the axis the file is already written around |

`ram` is the one that did not split, and the reason is worth reading before
splitting anything: its bound is a *ratio*, and `RACES`'s own doc comment records
a day spent discovering that six races could not carry it. Slicing the sample
would have rebuilt the flake that was just removed. Merging its duplicate sweep
still halved both its CPU and its wall clock.

### Then the disc opens, which is worth less than it looks

With the tail gone the suite is throughput-bound rather than tail-bound, so the
next thing to cut is CPU. The obvious target is the disc: `Archives::open` used
to walk the same image once per archive - `survey` opened it, walked the whole
ISO 9660 tree, and **dropped** it, then every `Container::open` behind it opened
and walked it again, twice over on a Pulse disc and eight times on a Wipeout HD
one. Each container also carried its own single-hunk CHD cache, so a caller
alternating `Data.wad` and `FE.wad` thrashed two caches that never saw each
other's hunks.

`survey` now hands its image back and every container mounts on it. Measured on
`Archives::open`, five opens, best of:

| image | before | after |
| --- | --- | --- |
| `pulse-ps2-eu.chd`, 3.7 GB | 47.2ms | **17.9ms** |
| `pulse-psp-eu.chd` | 27.5ms | **10.0ms** |

**Measure this sort of thing before spending a refactor on it.** The estimate
that motivated the work was that the disc-open path was a large fraction of
3,728s of CPU. It is not: 889 disc-backed tests at tens of milliseconds an open
is *single-digit percent*, and the suite was at 5.35 of 16 cores when it was
first proposed, so it would have bought nothing at all until the tail was split.
The measurement is the reason it is documented here as a modest win rather than
sold as the fix.

`oag_testdata::image` is the other half and is the larger one: a CHD is
compressed, so every read decompresses a hunk, and `Archives::open` costs
**31ms** against `pulse-psp-usa.chd` against **0.05ms** against the raw `.iso`
that `just extract-isos` writes beside it. `DiscImage::open` sniffs by magic, so
the two are interchangeable; the test helper prefers the extract when it exists
and is no older than the image it came from. A stale extract would feed wrong
bytes to 148 test files in silence, which is why the mtime check is not
optional, and `oag_testdata::exact` exists for the two files where the *image*
rather than its contents is the subject - `oag-disc`'s own ground truth diffs a
CHD against its extract, and `launcher_ground_truth` reads the directory the
images live in.

Together: 379s to **344s**, and the slowest single test from 321s to 184s -
mostly because less total CPU means less contention, not because that test got
faster.

### The ratchet, because none of this was anybody's bad commit

`ai_roll`'s 525s test budgeted its own cost honestly in a doc comment and passed
review anyway. `scripts/check-test-budget.py` (`just check-test-budget`, run by
`just test-data` itself) fails when the suite exceeds **450s** or a single test
exceeds **300s**, as a ratchet over a `BASELINE` that may shrink and not grow.
The ceiling is deliberately loose - a nextest duration is wall-per-test under
load, not isolated CPU, which is why these durations sum to 4,639s against
3,143s of real CPU - so it gates gross regressions rather than drift.

### Re-measured 2026-09-17, isolated: the split still holds, and a contended run is not evidence

A `lane/test-tail-split` pass was briefed against numbers that turned out to be
a contended `just test-data` run overlapping a concurrent lane's own gate - 6
of the ai_roll tests read 212-350s and `spawn_heading`'s forward test read
243s, which look like ceiling breaches. They were not: `CEILING` is checked
against a nextest duration that is wall-per-test-under-load by design (see
above), and this project has now cost real time twice to the same
misreading - the 2026-09-06/09-09 history this file already records, and this
one.

Measured instead with the machine confirmed idle - CPU busy 6.9-14.1% over a
3s `/proc/stat` sample, zero `nextest`/`rustc`/`rpcs3` processes running, no
other lane active - rather than by load average, which lags a finished run by
several minutes and read 7.0 at the moment CPU busy was 12.6%. **Load average
is a lagging indicator and the wrong signal for "is the machine free to
measure"; an instantaneous CPU-busy sample plus a process check is the right
one.**

`ai_roll_ground_truth`'s six full-grid tests, each its own process (`cargo
nextest run -p oag-game --run-ignored all -E 'test(/^ai_roll_ground_truth::/)'`):

| test (tier pair, seed) | 2026-09-13 | 2026-09-17 (idle) |
| --- | --- | --- |
| skilled/novice, held-out | within 158-165s band | **88.8s** |
| skilled/novice, default | within 158-165s band | **91.5s** |
| ace/elite, held-out | within 158-165s band | **96.8s** |
| ace/elite, default | within 158-165s band | **97.9s** |
| elite/skilled, default | within 158-165s band | **99.3s** |
| elite/skilled, held-out | within 158-165s band | **99.7s** |

`spawn_heading_ground_truth` (`-E 'test(/^spawn_heading_ground_truth::/)'`):
forward **43.3s** (was 81s), reversed **37.1s**; the three per-source tests
5.5-31.2s (was 37s max). All comfortably under both the historical split
figures and `CEILING`.

**No cost regression despite the weapons work landed since 2026-09-13**
(rocket, mine, plasma, disruptor, LeachBeam slowdown, wrecked-opponent
respawn, and the multiplayer per-slot `Race::tick` input change) - if
anything these tests got faster, plausibly from unrelated CPU-cost
reductions elsewhere in the same window rather than from anything these
tests touch. **The split from 2026-09-09 needs no further work**: `ai_roll`
has no valid split beyond the one it already has (its own doc comment and
`git show 879b3dfe` already argue why a per-circuit split would change the
assertion rather than merely partition it), and `spawn_heading` is already
split on both its available axes. Every `check-test-budget` red seen this
session was contention, not drift.

### The race itself was the unoptimised cost (2026-10-01)

The table above left `oag-game` and `oag-render` at `opt-level = 0`. That was
right when the sim lived in `oag-race`, and stopped being right when the whole
race tick (`crates/raceplay/src/`) and the particle systems it steps moved into
those two crates: `ai_roll`, `ram`, `eliminator_finish`, `difficulty` and the
rest of the sim-driving ground-truth tests were running the race unoptimised.
Three changes, all in `Cargo.toml`'s profiles, none touching float semantics
(`opt-level` keeps IEEE; the determinism hashes and the all-twelve
`a_lone_craft_gets_round_the_circuits_it_is_known_to_get_round` output are
byte-identical before and after, see below):

1. `oag-game` and `oag-render` at `opt-level = 2`.
2. `[profile.dev] incremental = false`. Incremental mode uses 256 codegen units
   and, at `opt-level = 2`, stops small `#[inline]` functions (`Vec3::from_array`,
   `Iterator::next`) inlining across them: `perf` showed `Vec3::from_array` at 11%
   of a sim test as a real call. Measured on the two sim tests in
   `eliminator_finish_ground_truth` + `difficulty_ground_truth`, user CPU
   (machine loaded by other members, so read as ratios): oag-game at O2 with
   incremental 50s + 24s, without 30s + 16s, plus `oag-render` at O2 22s + 10s.
   It also lets `sccache`, the rustc wrapper in `~/.cargo/config.toml`, cache our
   own crates; it refuses incremental ones.
3. `[profile.dev.package."*"] debug = false`. Third-party DWARF was over half of
   a 91 MB test binary (now 41 MB) and of the sys time spent linking 130 of them.
   Our own crates keep `line-tables-only`, which is what a failing test is read
   from.

And one source fix the profile pointed at: `oag_texture::bcn::bc7` read its
bitstream a bit at a time and built each texel then `swap`ped channels, which
the compiler turned into byte stores reloaded as a word (a store-forwarding
stall at 54% of the function). A `u128` shift-and-mask reader and a rotation
written as a choice of whole arrays halve the Omega GNF pixel sweep
(`data00_gnf_entries_decode_or_refuse_by_name` 152s to 77s). The bc7 unit tests
and the ground-truth sweep still pass unchanged.

A fourth, separate bug: `crates/game/build.rs` named the worktree's own
`refs/heads/<branch>` as a `rerun-if-changed` path. Refs live in the common git
directory, so in every linked worktree that path never existed, cargo treats a
missing path as changed, and every cargo invocation rebuilt `oag-game` and
relinked its ~130 test binaries (a no-op `cargo test --no-run` cost 217 CPU-s,
now 0.7).

**Measured** (`just test-data`, same tree otherwise, all images present; the
machine ran other members' builds and tests throughout, load 15-55 at the start,
so wall clock is an upper bound and CPU is the figure to trust):

| | before | after |
| --- | --- | --- |
| tests | 5,831 | 5,831, all passed |
| user CPU | 5,855s | 3,667s with the profile change, **3,516s** with the bc7 fix |
| wall | 368s | 276s, then **232s** (suite per `check-test-budget`: slowest test 153s then 131s) |
| `a_lone_craft_gets_round...` | 53-57s | 15s, output byte-identical |
| `ai_roll` full-grid tests | 207-220s each | 98-100s each |
| `ram` | 242s | 129s |

What that costs: the edit-and-rebuild loop in `oag-game` pays more CPU, because
a non-incremental `opt-level = 2` rebuild of the 130k-line library and its test
crates replaces an incremental `opt-level = 0` one. A comment-only edit followed
by `just lint` + `cargo nextest run --no-run` measured about 370 CPU-s (7.7s
wall for lint, 47s for the build, load 37-48) against about 280 CPU-s before.
The data run saves roughly ten times what that costs, but a member iterating on
one test with `cargo nextest run -E 'test(...)'` should expect the first build
after an edit in `oag-game` to take longer.

**What is left.** The remaining tail is not scheduling: it is the PS2 intro
transcode (`ffmpeg`/libaom, about 130s, the floor), `omega_gnf_pixels` BC7
decode volume, ATRAC9 decode (`omega_wem_ground_truth`, 100s each, third-party
`atrac9dec` and a non-inlined libm `floor`), and in the sim tests
`oag_physics::collide::TriangleSoup::raycast_all` at 25% plus `raycast` at 14%
of a `ram` run: a brute-force walk of every triangle. A spatial index there
would speed every sim test and the game itself, but it must return hits in the
same order to keep the state hashes, so it belongs to a physics lane and is
recommended, not done.

### A quiet-machine run (2026-10-07)

One `OAG_REQUIRE_GAME_DATA=1 just test-data` with no other member building,
for the record: **7,126 tests, all passed, suite 373 s, slowest test 180 s**
(`ram_ground_truth`, then the `ai_roll` full-grid tests at 143-147 s), wall
376 s including the build. The load average was 34 at the start, the tail of
the `just` gate run straight before it, and 25-28 during the run, which is the
suite's own parallelism on 24 hardware threads rather than anyone else's work;
the desktop was in use. Against the 230-280 s recorded above for 5,831 tests,
the suite has grown by 1,295 tests and its tail is still the simulation
matrices, not the disc readers. The load-time lane that took this run
([Load time](load-time.md)) added one disc-backed test per change; none is in
the slowest twenty.

### Reopened archives, serial sweeps and an affected gate (2026-10-07, later)

With four members gating beside each other, the lead's full `test-data` run
(7,180 tests) measured **465 s**, over the 450 s suite ceiling. Its nextest
durations summed to **10,521 s**, which over 24 hardware threads is 438 s and
looks like a saturated machine. **It is not evidence of one.** A duration is
wall time under contention: two tests measured 8.6 s and 6.3 s alone and 26 s
and 29 s in that run. The CPU that run used was not recorded. The run after
the changes below used 85 min of user CPU over 328 s, about 0.7 of the machine.
Both kinds of fix paid off. Removing work (the HD reopen) shrank the sum, and
shortening the tail (the parallel sweeps) took the 178 s `ai_roll` tests out of
every `oag-game` selection. Three changes, none to an assertion:

- **The HD render ground truths reopened the disc per texture.** Their texture
  closure was `mesh::read_blob(spec, name)`, which opens the image and parses
  the PSARC table of contents on every call: one circuit in
  `hd_water_ground_truth` opened `hdfury-ps3-eu-dec.iso` **153,293 times**
  (`strace -e openat`, 76 s user and 63 s system time). The race never does
  this; its loader reads through `oag_assets::Archives`. A test-side cache,
  `archive_cache/` beside the tests (`crates/mesh/tests/`, with a copy in `crates/render/tests/`), keeps each `Container` and each entry
  read for the life of the test. The 20 HD render binaries went from **2,389 s
  of test time to 126 s** (`hd_water` alone 932 s to 15 s).
- **`ai_roll`'s six full-grid tests and `ram` raced their races in series.**
  Each grid test is 24 independent 18,000-tick races and `ram` is 40, and
  neither can be split further without changing what it asserts (a two-tier
  total, a ratio). `crates/game/tests/in_parallel/` races them on scoped
  threads and returns results in input order; the printed tables were diffed
  identical to the serial loop's. Isolated, at load 7-10: a grid test **68 s to
  7 s**, `ram` **89 s to 9 s**. This is the tail of every `oag-game` selection.
- **Members stopped running the whole suite.** `just gate-affected` and
  `just test-data-affected` (`scripts/affected.py`) test the packages a branch
  changed plus their reverse dependencies, and run every check in full. The
  selection is exactly nextest's `rdeps()` (2,904 tests for an `oag-mesh`
  change either way). `oag-core`, the simulation crates and the build inputs
  select the full suite. The lead runs the full gate once per merge batch.

| run | tests | suite | slowest | test-time sum | load |
| --- | --- | --- | --- | --- | --- |
| lead's full `test-data`, before | 7,180 | 465 s | 221 s (`ram`) | 10,521 s | members gating |
| full `test-data`, after | 7,271 | 326 s | 133 s (`ai_fork_split`) | 7,167 s | 20-38 |
| `test-data-affected`, `oag-mesh` change, before the `ai_roll`/`ram` change | 1,187 | 271 s | 178 s (`ai_roll`) | 5,365 s | 40-70 |
| `test-data-affected`, `oag-mesh` change, after it | 1,187 | 213 s | 125 s (`ai_fork_split`) | | 25-36 |
| `gate-affected`, same change (clippy + build + 1,717 tests) | 1,717 | 3 s run, 57-109 s total | | | 11-36 |
| member gate for that change, before: full `just` + full `test-data` | 12,783 | about 65 s + 465 s | | | |
| member gate for that change, after: both affected recipes | 2,904 | 57 s + 214 s | | | 25-36 |
| docs-only change, either recipe | 0 | 0 s | | | |

Every number here is under load and is an upper bound; the isolated figures
above are the ones to compare. `.config/nextest.toml` sets no thread count,
retries or slow-timeout, so all three are nextest's defaults. A release-profile
test build was not tried, because every crate on these tests' hot path has
been at `opt-level = 2` in the dev profile since 2026-10-01.

**The selector was rewritten on 2026-11-10** to follow what a test links, down
to the test module; its rules, what each could miss and the replay of 50
merges are in [`affected-gate.md`](affected-gate.md). The paragraph below is
still the reason a render lane gains little.

**Why the affected gate helps a render lane less than its test count says.**
Selection is per package, and every `oag-game` test binary links all of
`oag-game`, so a change in `oag-mesh`, `oag-render` or `oag-fx` selects
`oag-game`, which with `oag-render` was 78% of `test-data`'s test time. The
saving is largest for lanes in the format, texture, UI and title crates. For
render lanes it is the HD reopen fix and the parallel sweeps that matter.

**What is left, and whose it is.** The tail is now real decode and simulation
work: ATRAC9 (`omega_wem`, 118-128 s under load), BC7 (`omega_gnf_pixels`,
85-97 s, 87% of its CPU in `oag_texture::bcn::bc7`), and the 2048 race sweeps
(`ai_fork_split`, `magstrip_wire_2048`, `zone_airbrake_flaps`, `fire_law_inherit`).
In every simulation test the brute-force `TriangleSoup::raycast_all` and
`raycast` are still the largest cost (53% of an `ai_roll` grid race); a spatial
index that returns hits in the same order is a physics lane, recommended
again, not done. `in_parallel::map` applies to any of those sweeps whose races
are independent.

## Re-profiling the 2048 and Omega tail (2026-10-12)

Full runs that day measured 357-659 s against the 450 s ceiling, the slowest test
171 s. The tail was 2048 and Omega. What each slow test *was*, measured with
`cargo nextest run -p oag-game --run-ignored only -E 'binary(...)'` (a contended
number is an upper bound; the machine was shared all day, load 13-55 here):

| test | shape | before | after |
| --- | --- | --- | --- |
| `omega_wem` loose census, data00 / data08 | one sweep over 714 / 734 files | 94 s / 100 s | 15-23 s per shard, 4 shards each |
| `fire_law_inherit` 2048 | two race loads in a `for mode` | 141 s (72 s at load 10) | 51 s per mode |
| `zone_airbrake_flaps` 2048 | two modes, each two `oag-game` runs | 157 s | `single_race` 47 s, `zone` 8 s |
| `magstrip_wire_2048` crossfade | two race loads in a `for mode` | 49 s | 48 s per mode |
| `hd_ai_craft_laws` `field_on_*` | 5 seeds in a loop, per circuit | 88 s (sebenco, under load) | 17 s per seed |
| `hd_ai_craft_laws` lone board | 12 circuits in a loop | one test | 12 tests |
| `ai_fork_split` 2048 altima | **one** 12,600-tick race | 118 s | unchanged |
| `magstrip_wire_2048` `every_craft_visits...` | **one** 5,600-tick race | 113 s | unchanged |

What was done, none of it touching an assertion:

- **`omega_wem` loose census** is a sum over files, so each archive's sweep is
  four shards (every fourth file of the archive's path order), each asserting
  its slice's counts. The eight golden `Census` values add up field by field to
  the two the single tests asserted (714 and 734 files, 665 and 685 decoded, 1
  silent, 49 refused multi-channel in each); every file is still decoded.
- **A `for mode` around a race load is a test per mode** in `fire_law_inherit`,
  `zone_airbrake_flaps` (title by mode, six tests) and the 2048 crossfade table.
  The flaps test also runs its two frames (rest and brake) side by side, since
  they are independent processes.
- **`hd_ai_craft_laws`**: the seeds of `field_on_*` print and assert nothing
  across each other, so each of the 20 is a test (`field_on_vineta_k::seed_3`);
  the lone-opponent board is a test per circuit.

**What is left is one simulation, and it is physics.** Profiled with `perf` on
`a_2048_race_fires_on_the_original_law`, which flies no tick: **95% of the
time is `TriangleSoup::raycast_all` and `raycast`** (a linear scan of every
triangle per ray), in a 2048 `SingleRace` load and `Race::start`. A 2048 `Zone`
load takes 8 s and a `SingleRace` 47 s, so the cost is in the race setup. The
two single-race tests above cannot shard: their assertion is over one race's
edges and forks. A spatial index returning hits in the same order is the lever
for every row still over 100 s; it is a determinism-bound `oag-physics` change
and was outside this lane. The same finding is recorded above for `ai_roll`.

**Full-run tail after the change** (`just test-data-affected`, 1,138 tests of
`oag-game`'s dependants, load 20-100, so the numbers are inflated): suite 289 s,
slowest 173 s (`ai_fork_split`), then `magstrip_wire_2048` 160 s and the 2048
loads at 74-92 s. No Omega, flaps or HD field test is in the top ten.

## Trimming redundant walks (2026-10-12)

A full `just test-data` on `main` that day was 8,005 tests, 832 s wall under
load and 12,908 s summed. Earlier passes had split the matrices and the tail,
so this one went after **redundancy**: tests that each open the same archive
and read, decompress or decode the same entries, since `cargo nextest` runs
every test in its own process and shares nothing between them. The rule this
became is in `CLAUDE.md`'s test-budget section.

Measured with the affected binaries alone, before (`main` at `d45272070`) and
after, back to back under the gate lock at load 10-18 (contended, so read the
ratio rather than the seconds):

| | tests | summed | wall |
| --- | ---: | ---: | ---: |
| before | 159 | 3,079 s | 214 s |
| after | 142 | 1,458 s | 108 s |

| binary | before | after | what changed |
| --- | ---: | ---: | --- |
| `omega_gnf_ground_truth` + `_pixels` + `_mips` | 1,366 s, 27 tests | 988 s, 17 tests | one binary reads each `.gnf` once and holds it to the parse, decode and mip-chain claims; the decode is reused for the chain's base comparison |
| `hd_ai_craft_laws` | 572 s | 127 s | the 20 print-only `field_on_*` runs gated on `OAG_SWEEP` |
| `sblk_cue` + `sblk_child` | 332 s | 61 s | one shared `banks_in` that decompresses four bytes of an entry before reading it whole |
| `gxp` | 132 s, 4 tests | 36 s, 1 test | four claims over one walk of the packages |
| `gtf` | 98 s, 7 tests | 31 s, 3 tests | five whole-disc claims over one walk |
| `pvs`, `collision`, `alpha_test_reference`, `vex_ps2`, `payload_coverage`, `cloud` | 315 s | 152 s | one shared `wad_walk` that sniffs 16 bytes before decompressing |
| `text_display_type` | 78 s | 16 s | a UTF-8 head sniff before the full read |
| `pob_*`, `psys_inventory` | 114 s | 42 s | `Archive::peek` now decodes only the head of an LZSS entry |
| `novice_jump` + `novice_respawn` | 70 s | 0 s | six print-only diagnostics gated on `OAG_SWEEP` |

Two shapes account for nearly all of it:

- **Decompress everything, keep a few.** A walk over the PS2's `WADS2.WAD`
  (7,200 entries, 221 MiB of LZSS unpacking to 516 MiB) to find its 44 sound
  banks or its `.vex` files read and decompressed every entry, and
  `Archive::peek` did the same to return four bytes. A literal costs nine bits
  and `lzss::decompress` stops at the length asked for, so a head of
  `ceil(9 * n / 8) + 1` stored bytes always yields `n`; each walk now rules an
  entry out on that head and keeps its own filter on the full blob, so the set
  found is the same (every count those tests pin is unchanged).
- **N tests, one walk each.** Tests in one binary that each called the same
  `survey()` or `for_every_*` became one test over one walk, each claim kept as
  a named function or type with its doc comment and assertions as they were.

**What did not change, and why.** The `ai_roll` full-grid tests recompute four
of twelve tier-by-seed grids, but sharing them puts four grids in one test,
past the per-test ceiling under load. `replay_ground_truth` records each title
three times, once per property, which is that file's documented tail split.
The `rcsmodel_decl`, `rcsmodel_material` and `psp2_rcsmodel` repeats are about
6 s a walk, and those files keep a claim per test for legibility. A head sniff
in `vex_class` and `lane_band_census` bought nothing (their archives are stored
uncompressed) and was not kept.

## Trimming redundant walks, second pass (2026-10-12)

The first pass's leftover list, worked in order, and two library speedups the
first pass pointed at. Measured the same way: the affected binaries alone,
before (`main` at `5f7c2d2db`) and after, back to back under the gate lock,
load 7-20 before and 15-17 after (contended, so read the ratio).

| | tests | summed | wall |
| --- | ---: | ---: | ---: |
| before | 160 | 2,809 s | 197 s |
| after | 135 | 1,823 s | 129 s |

| binary | before | after | what changed |
| --- | ---: | ---: | --- |
| `omega_gnf_ground_truth` | 1,164 s | 781 s | the BC7 decoder: mode, subset row, anchors, index roles and weight tables chosen once per block, indices from one 64-bit window; about a quarter faster per block, bit-exact |
| `hd_trackwall` + `spawn_heading` | 655 s | 458 s | `hd_trackwall`'s grid claim runs on the race `spawn_heading`'s HD sweep already loads, the same 28 circuits with the same options |
| `omega_psarc` | 136 s | 16 s | a `.gnf`'s magic read from its first block when that block is stored raw; the whole entry is read by the GNF sweep |
| `hd_ambient_role_census`, `hd_amphiseum_wall_material` | 49 s | 4 s | `oag_mesh::mesh::rcs::scene_from` opens the archive once, not once per texture |
| `psp2_sky_fog` | 106 s | 45 s | one load per circuit for the dome and the fog claim |
| `hd_engine_flare` | 85 s | 39 s | seven load-only claims share one load |
| `hd_original_ai` | 112 s | 47 s | the three Easy readings share one run |
| `gxt` + `gxt_coverage` | 123 s | 93 s | the coverage claim rides on the sweep's walk |

**The two library changes are bit-exact, proved on everything the ground truths
read.** BC7: a digest of every texel `decode()` and `decode_bc7_level()` produce
for all 15,677 Omega `.gnf` entries (every mip level, nine archives) is
identical, and the replaced decoder stays in `crates/texture/src/bcn/bc7/tests.rs`
as an oracle held equal on 1.6 million generated blocks. PSARC: one reused
decompressor per entry, inflating into the entry's own buffer, with the old call
as the fallback for any other outcome; a digest of all 130,546 entries of the 40
PSARCs this project reads (HD through both ISOs and the extracted copy, the HD
PSN download, every 2048 package, Omega) is identical. HD archives read 15-25%
faster, hashing included; 2048's barely deflated packages are unchanged.

**A fix the sweep turned up.** `ps2_texture_ground_truth` skipped every blob
`ps2_texture::header` refused, then asserted a total size `header` had already
guaranteed, so a texture whose size does not close vanished unseen. Two exist,
the "two outliers" `docs/formats/ps2-texture.md` already records; they are now
named in the test and any other one fails.

Not changed, with why, is in the open thread for the next pass:
`replay_ground_truth`, the `rcsmodel_*` repeats and the `ai_roll` grids are
an open call.

## Dependency graph clean-up (2026-10-05)

`cargo shear` found 29 unused or misplaced dependencies; they were removed and
`just check-unused-deps` now fails the gate on any new one. Three layering cuts
shortened the longest normal-dependency chain from 10 crates
(`oag-game -> oag-raceplay -> oag-livery -> oag-render -> oag-fx -> oag-mesh ->
oag-pulse -> oag-assets -> oag-texture -> oag-formats`) to 8
(`oag-game -> oag-raceplay -> oag-hud -> oag-ui -> oag-2048 -> oag-assets ->
oag-texture -> oag-formats`):

- `oag-mesh` no longer depends on `oag-pulse`. The PS2 texture-name rule
  (`ps2_texture_name`, `ps2_strip_build_prefix`) lives in `oag_formats::wad`
  beside `hash_name` and `oag-pulse` re-exports it; Pulse's animated-texture
  table and its two consumers (`animated_v_cycles`, `is_blink_light_texture`)
  moved into `oag_pulse::textures`.
- `oag-livery` no longer depends on `oag-render`. `build`/`plain` of the hull's
  extra pass moved to `oag_mesh::mesh::shine_pass`; `oag_render::shine` keeps
  the blend state and the per-frame coordinates.
- `oag-ui` no longer depends on `oag-gameplay`. `Button`, `Input` and
  `button_from_name` moved to `oag_core::buttons` (plain bit vocabulary, no
  floats; `oag-core` is already under both crates, so no new crate was worth
  its weight) and `oag_gameplay::input` re-exports them.

`scripts/check-dependency-rules.py` gained rule 3: `oag-fx` (and since 2026-12-24 `oag-fx-render`), `oag-gpu`,
`oag-mesh` and `oag-post` may not reach a title data package. `oag-render` is
not covered yet: it still reads `oag-pulse`'s presentation tables (`loading`,
HUD). No ADR changes; none of the cuts alters a recorded decision.

## Title-identity ratchet (2026-10-06)

`scripts/check-title-branching.py` (`just check-title-branching`, in the `just`
gate beside `check-size`) is a ratchet over a per-file `BASELINE` of
title-identity comparisons - `title.name == oag_hd::TITLE.name` and its kin - in
every crate that is not a title package. 37 sites in 20 files at landing, none
migrated. A file may drop, never rise; a new file may have none. **Complete
2026-10-06: the last site (HD's English preselect, now
`Looks::skips_language_picker`) migrated and `BASELINE` is empty.** The script
stays in the gate as the guard: any new comparison in a generic crate fails it.
The decision
behind it, and the migration order, are
[ADR-0058](adr/0058-per-title-behaviour-is-title-data-with-provenance.md): the
workspace's dependency arrows do not change.

## Title-reach ratchet (2026-10-06)

`check-title-branching` guards a generic crate *deciding by title*; the same coupling
also shows up as a generic crate *naming a title package by path* -
`oag_pulse::hud::ART`, `oag_hd::campaign::SCREEN_ENTRY` - which keeps the Cargo
edge to that title alive and makes the crate unbuildable without it.
`scripts/check-title-reach.py` (`just check-title-reach`, in the `just` gate) is a
ratchet over a per-file `BASELINE` of `oag_(pulse|pure|hd|omega|2048)::` references in
non-comment, non-test code of every crate that is not a title package. Same rules as its
sibling: a file may drop, never rise, a new file may have none, a lowered file prints a
hint. 190 references in 51 files at landing (`--by-crate` prints the per-crate sums).

The **end state** is that generic crates depend on `oag-title` only and take a
`&'static Title` (or a value off it, each per-title choice carrying its `Origin`),
and the title packages are reached from the composition root alone: the registry in
`crates/source/src/title.rs` and `oag-game`'s entry (`main.rs`, `bin/`), which the script
names as its allowed reach points. Once a crate reaches zero its title dependencies
can leave `Cargo.toml` (`check-unused-deps` then holds them out) and
`check-dependency-rules.py` can forbid the edge.

`oag-hud` was first: its one non-test reference was `pub use oag_pulse::hud::layouts`
(only a game ground-truth test read it, so the test now names `oag_pulse` itself); its
`oag-pulse` and `oag-hd` dependencies moved to `[dev-dependencies]`, used by its tests
only. Rendered output is unchanged (byte-identical captures, six titles by three modes).

## Effect handles (2026-10-06)

A race plays the disc's own `Data\Psys` effects by [`oag_title::Trigger`], not by
string. `oag_title::Effects` is an array indexed by `Trigger` (one effect per
trigger, so a wreck's three effects are three triggers), built with the
`const fn` `Effects::with` from `Effects::engine(origin)`: the engine's own
names, which Pulse measured and every other title tries by inheritance
(`Origin::InheritedFrom("Wipeout Pulse")`), plus the triggers a title answers
for itself (weapon-hit sparks, the weapon spark, the absorb burst, the wreck).
The names, and the RE evidence that sat on `oag-raceplay`'s `effect_names.rs`
constants, live in `oag_title::engine_effects`.

The loader loads `craft_title.effects.names()` (each once, in `Trigger::ALL`
order, then the scenery names a circuit's own data may name) and resolves them
once into `oag_raceplay::EffectHandles`, `[Option<Arc<Effect>>; Trigger::COUNT]`.
A firing site indexes it, so a misspelt effect is a compile error and the
per-frame sites (engine flare, LeachBeam energy) no longer scan a string
list. `RACE_EFFECTS` is now derived from the titles' tables, with the same
39 names. `Trigger::ALL`/`COUNT` is a plain enum plus a length test: a macro
waits for a second enum with the same shape.

What changed on screen: nothing (72 plus 66 headless frames, six sources,
byte-identical). What changed in the load report: a title no longer loads the
four per-title triggers' effects it does not answer (HD's wreck set and
LeachBeam spark, 2048's and Omega's weapon spark, absorb, LeachBeam spark and
wreck set), because nothing fired them there; Pulse's report is unchanged
bar the HD-only weapon spark it never had.

## Shader validation at build time (2026-10-06)

`naga` otherwise runs only inside `wgpu::Device::create_shader_module`, so an
undeclared name or a type mismatch used to surface at race start.
[ADR-0059](adr/0059-render-shaders-are-wesl-compiled-to-wgsl-at-build-time.md)
moved `oag-mesh` and `oag-post` to WESL; `oag-shader-check` (a build-dependency,
never a normal one) now makes the build the first place a shader is checked.

- **A crate that owns shaders has a `build.rs` that calls it.** `link` links a
  WESL module (names unmangled, so overrides, entry points and bindings reach
  `wgpu` as written), validates the text the crate will `include_str!`, then
  writes the artifact. `check_dir("src", &[..])` walks a directory for `*.wgsl`,
  so a new shader is covered without a list to forget. These crates call it,
  and keep every shader but the screen-filter presets as WESL under `shaders/`
  (`link_each` for one artifact per module): `oag-mesh-render`, `oag-post`, `oag-fx-render`,
  `oag-render`, `oag-present`, `oag-view` and `oag-game`.
- **Shared modules** live in `crates/shader-check/shaders/` and are imported as
  the package `oag_shaders` (`import oag_shaders::fullscreen::fullscreen_triangle;`):
  `fullscreen`, `colour`, `bytes`, `target`, `scene_vertex`, `quad`. `link`
  mounts that directory with a `wesl` `Router` beside the crate's own
  `shaders/`, and emits `rerun-if-changed` for it, since `wesl` reports only the
  crate's own files (an edit to a shared module was checked to rebuild
  `oag-post`). Items are `public`. Only bodies equal in meaning are shared; the
  list of what was kept apart, and why, is in ADR-0060.
- **Stable output.** `link` stable-sorts the declarations before writing,
  because `wesl` printed them in a different order each build; two builds of an
  unchanged shader are now `cmp`-equal.
- **The check is what `wgpu` does**: `naga`'s WGSL front end, every
  `ValidationFlags` on, and no optional capability. The renderer requests none
  (its `required_features` are texture compression and timestamps), so a shader
  that needs one fails the build as it would fail the device. Revisit if a
  shader ever needs `enable f16` or push constants.
- **Not every `.wgsl` is a module.** `oag-post`'s `screen.wgsl` is a prelude and
  `assets/shaders/screen/*.wgsl` are preset bodies; neither parses alone (and
  stay plain WGSL, ADR-0060, because they are concatenated and loaded at runtime). They
  are validated by `Preset::validate` at runtime and by `oag-game`'s screen
  tests, and `oag-post`'s `build.rs` names `screen.wgsl` in its skip list.
  A skipped file is named with its reason there, never silently.
- **A failure names where it is.** The message is `naga`'s own, then the
  generated line with three lines of context. For a WESL artifact it adds the
  declaration the line sits in, the module that declaration came from (via
  `wesl`'s source map, which stays populated under `ManglerKind::None`), the
  declaration's line in that module and the first line of it that spells the
  text `naga` pointed at. The artifact is printed from the syntax tree, so a
  line inside a declaration does not carry over exactly; the last of those is a
  search, not a mapping. WESL syntax errors still come from `wesl` itself, with
  module and line.
- **Cost**: a clean `cargo build -p oag-mesh -p oag-post` 62 s before and 41 s
  after on a loaded machine (the difference is noise; `naga` is already in the
  graph), and a build-script re-run is about 2 s either way.

## The speed plans stopped being learned at every `Race::start` (2026-10-14)

`just test-data` read 968 s on `main` against the 450 s ceiling, twice, on an
idle machine, with summed test time 4,901 s the day before and 7,064 s then.
The growth was in tests that only **start** a race: `Race::start` learned this
project's driver's speed plan, hd-opponent-variant-2's per-hull adapted plans
and the route plans, whether or not anything flew them (`spawn_heading`'s PS2
test never ticks). `Race::start` now learns nothing; the head of
`Race::tick`, `SimRace::speed_plan` and `SimRace::plan_of` learn the plans
(`SimRace::ensure_speed_plans`) when an opponent flies this project's driver, the
player's autopilot is on, or the circuit has a fork. See
[ai.md](../gameplay/ai.md), "Which AI flies".

Measured per test binary, back to back under the gate lock, load 0.7 to 3.6
(sum of test times; slowest test):

| Binary | before | after |
| --- | --- | --- |
| `spawn_heading_ground_truth` (12) | 527 s (122 s) | 174 s (52 s) |
| `speed_plan_ground_truth` (8) | 355 s (51 s) | 100 s (18 s) |
| `stall_rescue_ground_truth` (5) | 173 s (41 s) | 153 s (37 s) |
| `pure_chain_walk_ground_truth` (4) | 118 s (103 s) | 117 s (102 s) |
| `hd_opponent_variant_ground_truth` (4) | 115 s (75 s) | 88 s (63 s) |

A test that ticks our driver still pays for the plans. One race's cost, release
build, `--ai ours`, from the log timestamps: Pulse `16_Track` the reference plan
1.1 s plus the per-hull adapted plans 0.45 s (a quarter), HD's default track
3.4 s plus 1.8 s (a third), the adapted ones on threads. The adapt was not
optimised in this pass. `pure_chain_walk` never reads a plan: its time is the
campaign walk.

## One integration-test binary per crate (2026-10-13)

`just test` spends about 2 s running tests and minutes compiling them, and most
of that compile was linking: every `tests/*.rs` file was its own test binary,
533 of them, each linking its crate's whole dependency graph (269 units for
`oag-game` alone, about 2 s each). Three changes:

1. **One binary per crate.** Every crate with more than one `tests/*.rs` sets
   `autotests = false` and names one `[[test]]`, `tests/it.rs`, which declares
   each file as a module (`mod wad_ground_truth;`). As a crate root in
   `tests/`, it finds every file where it already was, so no file moved and no
   test changed (`cargo shear` follows a plain `mod`; it does not follow a
   `#[path]`, which an earlier attempt used). A test is now
   `<file>::<test>` in binary `it` rather than `<test>` in binary `<file>`, so
   `cargo nextest run -p oag-vex wad_ground_truth::` selects one file's tests.
   A shared helper (`tests/<name>/mod.rs`) is declared once at the root, and a
   file's `mod <name>;` became `use crate::<name>;`. `oag-physics`,
   `oag-gameplay` and `oag-ai` keep a binary per file, because CI runs their
   determinism test by `--test determinism`.
2. **`oag-game` is split five ways by first letter** (`it_a_g`, `it_h_l`,
   `it_m_o`, `it_p_r`, `it_s_z`). As one binary it was 65-80 s of rustc and the
   last unit of a cold build, and an edit to any test file rebuilt all 267
   files. Five ranges cost about 70 CPU-s more in a cold build than one binary
   (shared generic code is compiled once per binary). In return they build in
   parallel, and an edit to one test file rebuilds a fifth of them.
3. **`just test` passes `--tests`**, as do `test-affected`, `check-schemas` and
   CI. Plain `cargo nextest run` also links every example and never runs them:
   283 units, 216-249 CPU-s of a cold build. `just lint`'s `--all-targets`
   still type-checks them.

A new test file is compiled only once it is listed in its crate's
`tests/it*.rs`. Each listing carries `every_test_file_is_listed`, which
fails until the file is listed exactly once.

**Measured.** Every build was cold, with no `kache` and a fresh build
directory. Each one ran under the shared test lock with `jobs = 8`, at load
6-14. A second agent's runs held the same machine between builds.

| | before | one binary per crate | plus five `oag-game` binaries and `--tests` |
| --- | --- | --- | --- |
| cold `cargo test --no-run` wall | 308-323 s | 267 s | **254 s** |
| user + sys CPU | 2,603-2,728 s | 2,161 s | **2,023 s** |
| units built | 1,412 | 918 | 638 |
| build directory | 24 GB | 7.6 GB | **3.6 GB** |
| touch an `oag-game` test file | 2-3 s | 28 s | 8 s |
| touch `oag-game/src/lib.rs` | 89-100 s | 47-48 s | **45 s** |
| touch `oag-vex/src/lib.rs` | 133-158 s | 84-97 s | **88 s** |
| touch `oag-core/src/lib.rs` | 132-152 s | 80-91 s | **83 s** |
| `cargo nextest run --workspace` | 10.3-11.0 s | | 8.9-9.4 s |

For the incremental rows the build was settled first, then one file was
touched and rebuilt, and a rebuild with no change afterwards took under 2 s.
Each range is the default run against the `--tests` run. Test counts were
compared name by name with `cargo nextest list`, both default and
`--run-ignored all`. Nothing went missing, and the only new tests are the 26
listing guards.

The one row that got worse is touching a single `oag-game` test file. Before,
that rebuilt one small binary. Now it rebuilds a fifth of the crate's tests.

**Left alone, with the reason.** The workspace builds `wesl`, `wgsl-parse`,
`wgsl-types` and a `wgsl-in`-only `naga` twice, about 110 CPU-s. One copy is
for the build scripts through `oag-shader-check`. The other is for
`oag-shader-check`'s own unit tests. `cargo build -v` shows the only difference
is `-C lto=off`: `[profile.dev] lto = "off"` reaches target units, and
`build-override` cannot set `lto`. Dropping `lto = "off"` would put thin-local
LTO back on every crate, which costs more than the duplicate. The linker is
already `rust-lld`, the 1.90+ default on x86_64 Linux.

## The collision world's broadphase (2026-10-13)

`just test-data` measured 822 s with one red, 12,535 s summed. Most of the work
this day removed redundant walks. `ai_roll` raced each interior tier twice, and
`replay` recorded each title three times. `pure_chain_walk` read 16 circuit
entries once per event, 160 events per pressing. Nine BallisticNG and Unity
tests each unpacked all 79 Workshop bundles. The PS2 track-texture claim loaded
32 circuits that `spawn_heading` already loads.

Then the profile. No `perf` is installed, and `ptrace_scope=1` stops a sampler
from attaching to a sibling process, so the test ran as a child of gdb, which
stopped it every quarter second.

A de Konstruct race put 58% of its CPU in raycasts, most of that in
`CollisionWorld`'s loop over its colliders. A circuit is about 200 colliders of
at most 32 triangles each, and every ray asked every one.

`CollisionWorld` now holds one `Bvh` over every triangle of every collider. The
items are numbered so that ascending order is ascending collider, then ascending
triangle, which is the scan's own order. A query gets exactly the triangles each
collider's own walk would have produced, and the scan's two nearest-hit
comparisons are kept apart. The answers are therefore the scan's by
construction. The printed output of twelve sim ground truths is identical before
and after.

Isolated CPU-s, load 2-20:

| test | before | collider-level BVH | one tree |
| --- | ---: | ---: | ---: |
| `ai_roll`, one seed's grid | 554 | 293 | 248 |
| `speed_plan` | 93 | 57 | 46 |
| `race_ground_truth`, lone craft | 41 | 24 | 20 |
| `stall_rescue`, Ace | 37 | 21 | 16 |

Full runs under the gate lock, `time` around nextest:

| run | tests | suite | user + sys | summed |
| --- | ---: | ---: | ---: | ---: |
| `main` at `c80ed0082` | 8,295 | 822 s, 1 red | | 12,535 s |
| redundant walks removed | 8,276 | 738 s | 10,413 s | 11,181 s |
| plus the collider-level BVH | 8,323 | 610 s | 8,380 s | 9,069 s |
| plus one tree | 8,341 | 583 s | 8,063 s | 8,616 s |

**It is still over the 450 s ceiling, and the tail is decode now.** In summed
time: `omega_gnf` 972 s (BC7, plus the PSARC reads), `omega_wem` 429 s and
`omega_music` 194 s (ATRAC9 in `atrac9dec`). In the simulation, a gdb sample of
a 2048 field race puts most of the remaining time in **speed plan learning**,
which every race that flies this project's driver pays again.

A duration under full load runs 3-8x its isolated time on this laptop: a test
that takes 13 s alone took 99-135 s in a full run. Compare isolated CPU, or
`time`'s user + sys, not nextest durations.

## Nearest-hit folds and batched walks (2026-11-24)

A headless HD Eliminator spent a third of its CPU in `Indices::overlapping`:
the hover, maglock, clip and sweep rays each collected their candidates into a
buffer, sorted them ascending and then folded them in that order, and a reset
contact asked each reset collider's own tree in turn for eleven rays a tick.
Four changes in `oag-physics`, each kept only if it moved the cycle count:

| Change | G cycles | Why the answer is the same |
| --- | ---: | --- |
| Base (`main` at `2565c911b`) | 18.24 | |
| `CollisionWorld::raycast` folds the walk: the nearest hit is the least `(distance, collider, t, triangle)` over every candidate | 16.73 | The scan takes each collider's least `(t, triangle)`, then the least `(distance, collider)`; `t * length` never decreases as `t` grows for a finite length that is not negative, so the two agree and no visiting order changes a total order. A `NaN` `t` or any other length takes the ascending scan, kept as the reference. `the_folded_nearest_hit_is_the_ascending_scans` |
| `CollisionWorld::nearest_reset`: one tree over every reset collider's triangles, folded the same way | 15.24 | A collider's box holds its triangles' boxes, so the per-collider box reject removed no candidate. `the_reset_tree_answers_as_each_reset_collider_in_turn` |
| `Raycaster::raycast_each`: a craft's hover probes walk once over the union of their boxes, each candidate folded into every ray whose own box overlaps it | 15.18 (from 15.45 in its own pair) | A box that overlaps a segment's box overlaps any box holding it, so each ray gets the candidates its own walk visits. `rays_cast_together_answer_as_each_cast_alone` |
| `CollisionWorld::nearest_reset_each`: a reset contact's swept ray and ten hull probes in one walk; the first ray in the old order that found something wins | 14.23 (from 14.98) | As the row above |

Measured on `hd_eliminator_hud_ground_truth::sweep_race_length` with
`OAG_SWEEP=1 OAG_SWEEP_DIFFICULTY=elite OAG_SWEEP_SEEDS=1-2` (two Elite score
Eliminators on HD, 10,858 and 33,664 ticks), a frame-pointer test build (the
recipe in "What the `speed-plan` pass measured"), `taskset -c 0-5 perf stat -e
cpu_core/cycles/u`, the two binaries run turn about three times each; repeat
runs agree to 0.6 % within a session and up to 1.4 % between sessions, which is
why each row is read against its own pair. Load 20 to 30 throughout. Every run printed the same
`(seed, end tick, laps)` lines.

- **Whole sweep**: 18.24 to 14.23 G cycles (-22 %), task-clock 8.15 to 6.35 s.
- **A tick** (samples under `Race::tick_sim_only`, `perf record -F 999`,
  pinned the same way, back to back): 6,438 to 5,079 samples over 44,522 ticks,
  0.145 to 0.114 ms a tick for the whole field. The broadphase (the walk, its
  folds, the `u32` sort and the reset queries) is 58 % of a tick before and
  47 % after; `Indices::overlapping` alone is 34 % of all samples before and
  9 % after, what is left of it being the hull probes' `region` and
  `raycast_all`.
- **Second witness**, Pulse: `ai_clean_lap_gate::track_07_flash` 15.17 to
  14.19 G cycles (-6.5 %), 5.77 to 5.35 s. Pulse's two-probe rig casts one ray
  above `FAST_PROBE_SPEED`, so it gains less from the batch.
- **No probe where no volume is near** (2026-12-25): `reset::contact` first asks
  the reset tree about one box round the swept hull, and builds its eleven rays
  only where a triangle's box meets it
  (`reset::tests::every_ray_ends_inside_the_bounds`). 18,500 instructions a tick
  less for eight craft on Pulse's `02_Track` and `03_Track`, of 406,500 and
  398,400 (`hash` of `ports/n3ds/check`, `perf stat -e
  cpu_core/instructions/u`, ticks 600 to 3,600), the same state hashes.
- `race_ground_truth::a_lone_craft_gets_round_the_circuits_it_is_known_to_get_round`
  prints the same twelve lines before and after, every circuit clean.

- **Render bench** (`bench-render hd --size`, release, both binaries passed by
  `--binary`, NVIDIA RTX PRO 2000 Blackwell laptop GPU): the same 7,019 frames
  and final state hash `94a2261ef5045e63` at all three sizes, before and
  after. `tick_us` p50 730 to 965 us at 1280x800, 648 to 435 us at 1920x1080
  and 550 to 525 us at 3840x2160, at load 7 to 26, and `record_us` and
  `submit_us`, which this change does not touch, moved by up to 40 % between
  the same pairs: at that load the bench cannot see a change of this size.

Measured and dropped: casting `hover::sweep`'s two rays together (fewer
instructions, +0.6 % cycles; why was not measured). Not tried again: a node holding its
children's boxes and a branch-free `Aabb::overlaps` (both measured on
2026-11-06, above). What is left is the walk itself (`Bvh::visit`, about 30 %
of the sweep, branch misses on about eighteen nodes a query) and the hull
probes' `region`, whose ascending order `raycast_all` needs.

## Test-data suite measurements

To find the slowest tests when a ceiling fires: `grep -E '^\s+(PASS|FAIL)\s+\[' target/test-data.log | sed -E 's/^\s+\w+\s+\[\s*([0-9.]+)s\].*\)\s+/\1 /' | sort -rn | head -20`.

Moved out of `CLAUDE.md`, which keeps the rules and the ceilings.

- **Size and time.** `just test-data` ran 7,271 tests in about 330 s at load 20-38 on 2026-10-07 (465 s before the HD reopen fix and the parallel `ai_roll`/`ram` sweeps; 368 s for 5,831 tests before 2026-10-01's profile change). The table under "Reopened archives, serial sweeps and an affected gate" has the per-step numbers.
- **Why the ceilings exist.** The suite went from 3:17 to 9:47 between 2026-08-17 and 2026-09-09 with no commit that looked wrong, and one test landed on 2026-09-06 was 525 s of a 587 s wall clock. The ceilings (450 s suite, 300 s per test, `scripts/check-test-budget.py`) are measured under load, so they gate gross regressions, not drift.
- **Contended wall clock is not evidence.** The same tree measured 456 s, 402 s and 415 s at load averages of 21, 17 and 2, with four, two and one tests over the per-test ceiling and a different test each time. Two agents read a contended run as a regression on one afternoon. The two `ai_roll` grid tests that trip it measure 76-79 s in isolation, against 95-114 s when the ceiling was set.
- **Skip cache (2026-10-13).** `scripts/test-data.py` records every test binary whose tests all passed in `target/test-data-pass.json`, hashed over the binary's bytes, its package's executables, its crate's `tests/*.rs`, `data/` (size and mtime), the repository files tests read (`REPO_INPUTS`) and the environment variables crates read. The next run skips a binary whose hash still matches and lists every skip by name before and after the run (`test-data: PARTIAL RUN: SKIPPED ...`). It builds with `OAG_GIT_HASH=test-data` so the embedded commit hash does not change every binary; `oag-game` recompiles once (about 45 s) when a plain dev build such as `just play` alternates with `just test-data`. The fingerprint has changed since, and affected runs share the record: [`gate-wall-time.md`](gate-wall-time.md), "Affected runs skip what already passed".
- **Skip cache measured, 2026-10-13.** No change: 2.6 s. A string change in `oag-game` reran its 7 binaries (1,936 tests, 387 s at load 15-23). A string change in `oag-texture` relinked 31 crates but only 8 binaries changed bytes (`oag-texture::it` and `oag-game`'s 7), 435 s. A rebuild of unchanged source is byte-identical, so a change the optimiser discards skips everything. `oag-game`'s binaries are most of what any run still pays.
- **Sliced run (2026-11-20).** `just lead-test-data` runs the suite as M slices (default 4), each `scripts/test-data.py --partition count:N/M` under its own `flock -o` on the gate lock, so a member's gate waits for one slice (6-8 minutes) and not the 28-42 minutes a contended full run took. nextest deals tests out after the filter (`list` ignores `--partition`; on a 3-way split of three small crates `count:` and `hash:` were both disjoint and complete, 42/39/38 against 37/36/46 tests, and both moved 4-10 tests between slices when the `-E` filter changed), so the skip set is fixed by a run's first slice. A binary is recorded green only when every one of its tests passed across the slices; the rule is `settle` in `scripts/test-data.py`, pinned by `just check-test-data-script`. The first full run on a fresh record (13,124 tests, 123 binaries, load 7-13, one member's gate between slices): 446 s, 401 s, 357 s and 451 s under the lock (1,655 s, 27.6 minutes, against a 430 s unsliced test phase on an idle machine: the slices lose the tail overlap and each pays its own `cargo nextest list` and fingerprint), and a plain `just test-data` straight after skipped all 123 binaries. The suite ceiling is not judged on a sliced run (every slice log carries `PARTIAL RUN`); each test is still held to its own 300 s. The slowest test, `omega_normal_map_ground_truth::omega_circuits_bind_the_normal_map_their_programs_decode`, read 201 s in its slice (ceiling 300 s).
- **Three tests over the 300 s ceiling (2026-11-23).** The lead's batch gates read `hd_missile_blast_ground_truth::the_explosions_streaks_draw_and_outlive_it` at 420 s, `hd_eliminator_hud_ground_truth::a_novice_score_eliminator_reaches_its_target_at_about_the_originals_pace` at 556 s and `omega_gnf_ground_truth::data00_slice_1` at 305 s, at load 20 to 40. Alone, user+sys CPU of the test process (nextest target runner, bash `times`), load 16 to 38:

  | Test | Before | After |
  | --- | --- | --- |
  | the streaks test (three `oag-game` runs) | 27.5 CPU-s | three tests, 10.4, 9.9 and 9.1 CPU-s (each run is its own process, so the sum is 29.4) |
  | Novice pace (24 races) | 201 CPU-s, 64.5 s wall at load 29 | 137.6 CPU-s, 25.3 s wall at load 16 (38.1 s at load 25 with four workers) |
  | `data00` slices (three) | 49.5, 33.3 and 30.7 CPU-s | eight slices of 10.6 to 19.0 CPU-s (sum 110) |

  The streaks claim is three tests, one frame each, every threshold kept. The Eliminator pace test loaded each race's picture and sound (`load`: sound-bank ADPCM, texture decodes, 3 CPU-s a race, 72 of the 201) although it reads score and laps; it now takes `load_sim` and `ViewSetup::headless()`, and its seeds run on eight workers that pull the next seed (no four-seed barrier behind a race that runs long). A median over 24 does not partition (twelve seeds measured 10 and six), so the test stays one test; its remaining cost is the simulation's own raycast broadphase (`oag_physics::collide::bvh`, 29 % of a race), which a determinism-bound change would have to speed up. Proof the sim is untouched: `sweep_race_length`'s per-seed `(end tick, laps)` is identical before and after for all 24 Novice seeds and all 12 Elite seeds. The `data00` slices are now `i % 8`: each slice mean (1.23 to 1.67) is under `MEAN_LIMIT` (4.0), and the whole archive's mean is the weighted average of its slice means.
- **Two more tests over the 300 s ceiling (2026-11-24).** The lead's batch gates read `trackfile_ground_truth::every_pulse_ps2_circuit_exports_and_reads_back_the_same` at 476 s and `pause_menu_ground_truth::pure_screens::the_rows_work_by_pad` at 713 s, at load 20 to 40. Both are work, not a wait: `drive_binary` has no sleep or wall-clock budget, so the wall clock is the CPU time stretched by the load. Alone, user+sys CPU of the test process and its children (nextest target runner), load 15 to 32:

  | Test | Before | After |
  | --- | --- | --- |
  | PS2 circuit walk (one test) | 75.6 CPU-s, 82 s wall at load 18 | six tests by catalogue index modulo 6: 9.8 to 20.6 CPU-s each (sum 77.4); slowest 30.7 s wall at load 31 |
  | the five pad rows (five `oag-game` runs in one test) | 63 CPU-s, 40.7 s wall at load 15 | five tests, one run each: 9.6, 9.8, 17.3, 17.8 and 46 CPU-s (restart reloads the race); slowest 57 s wall at load 31 |

  Every assertion is per circuit or per run. The PS2 walk's one aggregate, `host_pad_models == pad_models`, is a sum over circuits, so it holds for each slice exactly when it holds for the whole; each slice also asserts it walked at least one circuit. The pad rows were five independent runs of one script prefix (START resumes, CIRCLE does nothing, RESTART restarts below tick 100, QUIT leaves for the main page, PHOTO MODE opens the lens), each now its own test with the same script and assertion.
- **Redundant walks (2026-10-12 trim).** Three binaries read and BC7-decoded every Omega `.gnf`, two copies of one helper LZSS-decompressed all of `WADS2.WAD` to find its banks, four `gxp` tests walked the same packages, and `Archive::peek` decompressed whole entries to return four bytes. See "Trimming redundant walks" above.
- **What the 2026-11-02 tail pass measured.** Full `test-data --full` runs (10,406 tests), wall and summed per-test time: 430 s and 9,717 s at load 17, then 429.5 s and 9,715 s at load 3 to 13 (user + sys CPU for the perf-wrapped run: 8,617 s on 24 hardware threads, so about 19% of the thread-seconds idle). Four changes were tried, one at a time, each judged by a full run:

  | Change | Test or suite, before | After | Kept |
  | --- | --- | --- | --- |
  | `Archives::read_preceding` memoised under `memoising_reads`, trackfile walk opens its archives with it | PS2 walk: 128-130 s wall in the suite, 90 and 114 s of user CPU alone (load 32 and 19); trackfile file 272-277 s summed | 95-98 s in the suite, 62 and 64 s CPU alone (load 42 and 23); file 241-263 s summed | yes |
  | Autopilot class and difficulty test split into 20 tests (one load each) | one test, 120-124 s summed, 85-130 s wall | 160-168 s summed (four Omega loads at 2.5 GB each now overlap and slow each other: 22 s each in the suite against 17 s serial), longest 23 s | reverted: summed time rose, wall did not fall |
  | nextest priority tiers (the 26 tests over 45 s at 90, the long tests without `ground_truth` at 40) | 434.5 s and 445 s wall | 463 s and 467 s wall, sys CPU 19.7 against 16.2 min | reverted: starting the heaviest tests together costs more than the tail it saves |

  The two final-state runs (the first change only) read 462.6 s and 493.8 s at load 13-18 at the start and 36-39 at the end, against the 430 s baselines at a quiet machine, so the suite wall clock of this pass is **not** shown to have moved: the machine's own load (other members' builds, not held back by the gate lock) is larger than the change. CPU time moves less with load (user + sys per run, 8,617-8,977 s across all of them) and is the better yardstick. An overlap in one `oag-render` test pair (`omega_normal_map` builds the same Omega circuit models that `omega_transparency`'s 19 tests build, from nine archives against five) is a future share-one-pass candidate, left because the two build from different archive sets and a merge changes what each asserts.
- **What the `test-trims` pass measured (2026-11-02).** Less work per test, each timed alone (suite times are per-test wall in a loaded run, so read the alone numbers):

  | Change | Before | After | Why the claim holds |
  | --- | --- | --- | --- |
  | `an_uncapped_transcode_still_reports_a_total_to_divide_by`: the PS2 intro prefix a sixteenth, not a quarter (still `Extent::Whole`, `refresh: true`) | 30.5 s in the suite; 14-17 s alone at load 43 | 3.1 s and 6.8 s alone at load 50; 7.1 s in the suite | The claim is that an uncapped transcode reports a total the bar can divide by, within 5% of the frames encoded; the probe and the encode both exist for any cut at a pack boundary. |
  | `a_transcode_reports_its_frames_as_it_encodes_them`: only the first sixteenth of the reel is handed to `movie::open` | 3.8 s | 1.6 s alone | It asserts on the first 24 frames, which the prefix holds. |
  | `omega_wem_ground_truth::the_decoder_agrees_with_ffmpeg_up_to_polarity`: picks the smallest stereo and four-channel ATRAC9 files by directory size and reads only candidates until both are found | 9.9 s in the suite; 1.2 and 3.1 s alone | 0.2 and 0.3 s alone | Same two files as before (same printed lines), the rest of `data08` was read only to be sorted. |
  | `omega_transparency`'s Tech De Ra check moved into `omega_normal_map`'s pass over every circuit model | 2.7 and 4.2 s alone (five archives opened, one model built) | 0 extra | It builds the same model; the patch's where the patch ships one. Every assertion held unchanged on the patched model, so no number moved. |

  Left alone: `mp4_movie_ground_truth::the_intro_cache_is_lossless` (33 s in the suite) already transcodes a 90-frame prefix, and the transcode is a cache hit; 12.5 s of the 20 s alone is the byte comparison of all 90 decoded frames, which is the claim. A shorter prefix would drop the frames after the 1.5 s white fade that make the picture proof meaningful.

  The nextest priority 100 for the transcode test never applied: nextest takes the first override that matches for each setting, and the general ground-truth override (50) sat above it. `.config/nextest.toml` now lists the specific one first. A full `test-data --full` after these changes: 10,415 tests, all passed, 449 s per nextest, 10,179 s summed, load 20 at the start and 11 at the end (about 30 between); the tail-pass baselines were 430 s and 9,717 s, so **no suite-level win is claimed**: the run was loaded by other members and these changes remove under a minute of summed time.
- **What the `test-data-tail` pass measured (2026-11-02).** CPU of the test binary alone (`perf stat -e task-clock`), not wall:

  | Change | Before | After | Why the claim holds |
  | --- | --- | --- | --- |
  | `oag-net` `extract_ground_truth::<title>::<race>_reproduces` flies the two races `extract` already loaded (`extract::extract_keeping`) instead of loading each side again: four loads become two | Omega first circuit: 19.6 and 22.6 s CPU at load 12-15 (104 s wall in the suite) | 12.15 and 12.13 s CPU at load 14-17 | Same params, same per-tick hash comparison; the source race is loaded under the recorder and flown after it stops, and the extraction race is flown after `take_misses` ran for the load, with the test's own `take_misses` check still after the flight. Both races are resident at once (the cap used was 14 GB). |

  Not done, with numbers. The `view` half of those loads cannot be switched off at run time: `oag-raceplay`'s `view` is a compile-time feature and the `client` dev-dependency turns it on for the whole `oag-net` test binary (a `perf record` of the Omega test shows texture decode, `gnf::untile_level` plus `bc7`, near 12% of CPU; whole-file reads through the encrypted home filesystem about a third). `omega_transparency`'s 19 circuit tests alone cost 6.2 s (Tower) to 12.0 s (Amphiseum) of CPU each, roughly 170 s in all; five archive opens are about 2 s of each. `omega_normal_map` alone is 18.2 s. Folding the 19 into one pass saves the opens at most (about 40 s) and makes one 170 s single-core test, which the 2026-11-02 tail pass showed to lose; folding them into `omega_normal_map` changes the archive set (nine with the patch against five) and so what each asserts. Left as is. `ai_fork_split_ground_truth` in `in_parallel::map` moves wall to cores without reducing CPU, so it is not a CPU win.
- **What the `test-data-tail-2` pass measured (2026-11-03).** CPU (user + sys, bash `time` on the test binary alone, run twice, load 2-14; Omega's two states interleaved on one binary through `OAG_EXTRACT_DIR`):

  | Change | Before | After | Why the claim holds |
  | --- | --- | --- | --- |
  | `autopilot_original_ground_truth::an_opponent_flies_its_autopilot_by_class_and_difficulty` loads with `ribbon: true` | 47.4 and 47.0 s | 17.9 and 17.9 s | It reads `engage_opponent_autopilot(1)`, which is a rule of class, difficulty and title. The ribbon skips the `.rcsmodel` decode, which dominated a load: each Omega load fell from 8.4 to 3.1 s, HD 1.5 to 0.5 s, 2048 1.7 to 0.6 s. Same twenty loads, same assertion. |
  | `hd_opponent_variant_ground_truth::every_opponent_flies_its_own_variants_handling_not_the_players` (the file's options set `ribbon: true`) | 35.1 and 34.6 s | 12.0 and 14.1 s | It compares handling and slot tuning, which no art feeds. All four tests in the file pass. |
  | `extract_ground_truth` writes its extraction under `/var/tmp` (else `target/`; `OAG_EXTRACT_DIR` overrides) instead of `target/` on the encrypting home filesystem | Omega first circuit 12.2 s (sys 6.5), full grid 26.8 and 26.8 s, one lap 11.0 and 10.8 s | 9.4 s (sys 3.7), 17.1 and 15.7 s, 7.6 and 7.6 s | Same extraction and same comparison; only where the bytes go. A 2.2 GB extraction on `/tmp` (tmpfs here) cut sys the same way but would pin that much RAM per test, so `/var/tmp` is the default. |

  A `test-data --full` after these changes: 10,506 tests, all passed, 423 s per nextest, load 16 at the start and 13 at the end (24 at the peak); the slowest test fell from 186 s to 93 s. Against the lead's reads of 423 to 458 s at load ~32 this is not a controlled suite comparison; the per-test CPU table above is the evidence.

  Not done: a run-time sim-only load would also drop the texture decode of the Omega extraction loads (190 `cfg(feature = "view")` sites in `oag-raceplay::load`); the `ribbon` option reaches only the track-art part and an extraction's file set must stay what the lobby reads, so these loads keep the default.
- **Throughput-bound, not tail-bound (2026-11-05).** One full run (10,889 tests, load 20 to 30): summed test time 14,394 s over 16 threads is 900 s, against 925 s of wall clock, and the slowest test is 124 s, so priority cannot help and only less work can. 389 tests over 10 s hold 71 % of the time. Families by summed seconds: `omega_gnf` 830, `autopilot_original` 617, `omega_transparency` 591, `ai_clean_lap_gate` 541, `omega_wem` 423, `extract` 363, `vita_2048_original_ai` 347, `trackfile` 329.
- **What the `suite-lane-b` pass measured (2026-11-06).** Summed test time falls from 14,018 s to 12,321 s (-12 %), 10,950 tests, all passed, same command both sides (`flock` on the gate lock, `just test-data --full`, Intel ICD, `OAG_REQUIRE_GAME_DATA=1`), at `04bef8f73` and at the branch: wall clock 896 s to 787 s, load 4 at the start of the first and 8 at the start of the second, 13 to 21 over the minutes before each ended (other work outside the lock ran beside both, so wall is not evidence; the sum moves less). The brief's target was under 9,000 s, so the claim is **false**; the cuts that were honest are below. The "before" column is the same-session rerun at `04bef8f73` (14 of its tests failed on a half-linked `data/` and are filled in with the 2026-11-05 run's times); the 2026-11-05 run sums to 13,895 s.

  | Family | 2026-11-05 | rerun | after | Cut |
  | --- | --- | --- | --- | --- |
  | `omega_transparency` | 583 | 568 | 211 | `track_albedo::is_normal_map` decoded a whole 4096 square BC7 level to read 4096 texels; it decodes the blocks the samples fall in |
  | `omega_gnf` | 806 | 793 | 586 | BC7 decoder: one monomorphised copy per mode, and the three colour lanes interpolated in one multiply |
  | `omega_music`, `music_resume` | 388 | 400 | 183 | `oag-audio`, `oag-music`, `oag-sound` at opt-level 2 in the dev profile (they were the only hot crates left at 0) |
  | `trackfile` | 328 | 329 | 212 | `oag-livery`, `oag-trackfile` at opt-level 2; alone the PSP USA walk went from 30 s to 9 s |
  | `ai_clean_lap_gate` | 518 | 530 | 450 | `tick_sim_only` for the solo runs |
  | `ai_roll`, `ai_dekonstruct_*`, `vita_2048_original_ai`, `stall_rescue`, `pilot_assist_levels`, `difficulty`, `ai_fork_split` and others | | | | `tick_sim_only`; a few percent each in a loaded run |
  | `autopilot_original`, `omega_wem`, `extract`, `speed_plan` | 474, 370, 353, 253 | 407, 356, 351, 278 | 413, 370, 346, 276 | no cut that held |

  Alone, in CPU seconds, load 2 to 7 except the decoder row (alternating before and after builds, min of 25, load 14):

  | Change | Before | After |
  | --- | --- | --- |
  | `Texture::decode` of a 4096 square BC7 texture | 91 ms | 58 ms (the block decode alone, between two runs at falling load: 85 ms to 40 ms) |
  | `omega_vineta_k_binds_no_more_lookups_than_known` | 23.9 s | 5.6 s |
  | `omega_music_ground_truth::songs_slice_0_mix_to_their_segment_length` | 49-54 s CPU, 26 s wall | 27-30 s CPU, 6.3 s wall |
  | `trackfile_ground_truth::every_pulse_psp_usa_circuit_exports_and_reads_back_the_same` | 30-31 s | 8.7-9.1 s |
  | `ai_clean_lap_gate::track_01_flash` | 5.2 s | 3.8 s |

  Why each holds. The BC7 change is byte-identical: the decoded pixels of every `.gnf` in the eight Omega archives (hash over `decode` and the first two `decode_bc7_level` levels) are the same before and after, and `bcn::bc7::tests::bc7_matches_the_spec_order_decoder_on_every_mode` passes. `is_normal_map` takes the same texels: over the 12,235 block textures that the 19 Omega circuits, the 2048 circuits and HD's water walk bind, the old (`to_rgba`) and new sample lists compared equal. `quiet_replay_ground_truth` holds `tick_sim_only` equal to `tick` on the world hash every tick for one Pulse pack (eight craft, weapons in every hand); the other converted files were not compared drawn against sim-only one by one, only checked to pass and to read simulation state. For the clean-lap gate all 240 runs (48 rows x 5 perturbed runs) gave the same best lap, contact ticks, end state and deaths drawn and sim-only. The converted tests read `RaceSim` state only (laps, places, respawns, wall contact, driver state); none reads a cue, a message, a camera or the HUD.

  The opt-level 2 entries for `oag-audio`, `oag-music`, `oag-sound`, `oag-livery` and `oag-trackfile` reverse the "left at 0 for debuggability" column above for those five; the build-time cost of the extra optimisation was not measured.

  Measured and dropped. Whole-row `copy_from_slice` in the block scatter: no change. `atrac9dec` at opt-level 3: 12 % on one shard, inside the noise. The `omega_wem` decode is `atrac9dec`, a third-party crate, at about 15 ns per sample (1.6 G samples in 25 s for one shard); the IMDCT in it is already an FFT-shaped butterfly.

  Where the rest is (a CPU sample, in-process `SIGPROF` plus `backtrace`, since `perf` and `samply` are not available: `perf_event_paranoid` is 2 and `ptrace_scope` 1). The fork circuits' AI gate rows spend about two thirds of their CPU learning speed plans (`route_speed_plan`, `hull_ring_for`, `field_speed_plan`: 1.2 to 1.7 s per `Race::start` on `07_Track`), and the clean-lap gate learns them again for each of its five perturbed runs by design (the perturbation reaches the plans). The rest of a tick is `oag-physics` collision queries (`Aabb::overlaps`, the BVH walk, `nearest_reset`) and `oag_ai::Line::walk`. Omega-loading tests that open the `.pkg` spent a quarter of their time inflating PFSC sectors (`miniz_oxide`); fixed 2026-11-06, see the next item. Within an archive 14 to 27 % of `.gnf` texels are byte-duplicates of another entry (data02: 26.6 %); the slices split by `i % 3`, so most duplicates sit in another process.

- **Omega package read and `.gnf` duplicates (suite-decoders, 2026-11-06, Ryzen 9 7900, load 2 to 6).** `oag-disc` inflates PFSC sectors with `zlib-rs` (through `flate2`, already in the build for `chd` and `zip`) instead of `miniz_oxide`, and decrypts a 4 KiB XTS sector as one batch instead of a block at a time. A direct read of `data05.psarc` (685 MB) out of `omega-ps4-eu-patch.pkg`: 365 MB/s, then 455 with the inflate change, then 552 with the batched XTS; the byte hash is the same in all three. `perf` before: `miniz_oxide` 53 %, XTS 20 %. `omega_flies_the_original_autopilot` 9.25 s to 6.86 s. Tests that read `data/extracted` instead of the `.pkg` (`extract_ground_truth`, the `.gnf` sweeps) are unchanged: 7.2 s and 7.3 s. A `.gnf` slice's CPU is 60 % BC7 block decode, 11 % `decode`, 9 % untile; PSARC reads are under 2 %. Duplicate `.gnf` memoisation is not built: see the handover thread for the numbers.
- **What the `speed-plan` pass measured (2026-11-06).** Speed-plan learning and every race tick got cheaper with the simulation bit-identical. Same command both sides (`flock` on the gate lock, `just test-data --full`, Intel ICD, `OAG_REQUIRE_GAME_DATA=1`), at `8ede807ed` and at the branch: summed test time 12,611 s to 10,753 s, wall clock 804 s to 688 s, 10,961 and 10,966 tests, all passed. Load 6 at the start of the before run and 18 at the start of the after run, so the after run was the more contended one.

  | Family, summed seconds | Before | After | Change |
  | --- | --- | --- | --- |
  | `ai_clean_lap_gate` | 447 | 239 | -47 % |
  | `autopilot_original` | 372 | 256 | -31 %: the Pulse circuit tests about halve; the load-bound ones hold (`an_opponent_flies_its_autopilot_by_class_and_difficulty` 83 to 77 s, about 70 % `miniz_oxide` and AES) |
  | `vita_2048_original_ai` | 327 | 259 | -21 %; `miniz_oxide` and PVRTC on the load stay |
  | `speed_plan` | 280 | 142 | -49 % |
  | `ai_roll` | 227 | 121 | -47 % |
  | `ai_dekonstruct_*` | 234 | 104 | -56 % |

  One row, `ai_clean_lap_gate::track_07_flash`, user cycles on the P cores (`perf stat -e cpu_core/cycles/u`, repeat runs agree to 0.1 G, load 2 to 4), one change at a time (the rows from `reset_colliders` to `PadVolume::contains` were read with the two dropped changes below in the tree; the branch's own tip reads 18.9 before the last row):

  | Change | G cycles | Why it is bit-identical |
  | --- | --- | --- |
  | Base | 36.4 | |
  | `Line::with_strides` tabulates `max_curvature_stepped` for the span a driver asks every tick (11 units, `Tuning::curvature_span`): about twenty curvature readings a tick, three walks each | 28.4 | Each entry is what the walk computes at that sample, from the same index; any other span still walks. `a_tabulated_line_reads_the_same_bits_as_the_walk` |
  | `CollisionWorld::reset_colliders`: a reset contact asks only the reset colliders | 25.5 | The same colliders in the same ascending order; the tie rule is untouched |
  | Dense positions for `Spline::nearest`, no root unless the square is smaller | 24.7 | A length is the root of its square, so a square no smaller cannot be strictly nearer; the comparison that decides stays on lengths |
  | `takeoff_within` tabulated at `RUN_UP_REACH` | 24.1 | As the strides |
  | `PadVolume::contains` stops at the first axis outside | 23.5 | The length is zero exactly when every axis's square is. `contains_agrees_with_the_distance_at_every_face` |
  | `Raycaster::region`: a hull's ten probes share one broadphase walk, in `wall::resolve` and `plan::clearance` | 18.9 | A triangle whose box overlaps a segment inside the union overlaps the union, so each probe filters the candidates by the box test its own walk would have made, ascending. `a_region_answers_each_ray_as_its_own_walk_does` |
  | `Positions::nearest`: spheres round runs of 32 samples rule out most of the table | 17.9 | Only a run wholly past a length some sample cannot exceed is skipped, with a slack of 1e-4 over rounding of a few parts in ten million. `the_answer_is_the_scans_to_the_bit` |

  Equivalence: all 240 runs of `ai_clean_lap_gate` (48 rows, five perturbed runs each) give the same best lap, contact ticks, end state, deaths and end-of-run `RaceSim::state_hash` before and after (`diff -r` empty on a throwaway dump of those fields); `race_ground_truth::a_lone_craft_gets_round_the_circuits_it_is_known_to_get_round` prints the same twelve lines. No golden hash or determinism constant moved. Measured and dropped, each within the noise on `track_07_flash` and `track_01_flash`: stored segment lengths for `Line::walk` (+0.6 G cycles alone, -0.2 G at the tip, a table load is not cheaper than a root); a BVH node holding both children's boxes (-0.1 G; the walk averages 18 nodes and 7 leaf tests a query and its cost is branch misses, 25 M queries a row); `Aabb::overlaps` without early exits (no gain). What is left on that row: the single rays (`hover`, `maglock`, `clip`, `sweep`) are 14 % in `Indices::overlapping`, `CageTrack::locate` 3 %, `PadVolume::contains` 5 %, `hull_probes` 5 %.
- **What the second `speed-plan` pass measured (2026-11-11).** A plan build no longer drives twice what it would drive identically ([`ai.md`](../gameplay/ai.md), "What a build does not drive twice"). Before is `3aee844f0`, after the branch; one process each, `learn_speed_plans` on a clone of the started race, process CPU (user plus system of every thread, `/proc/self/stat`) and physics steps actually driven (a counter in `Course::tick`, both in a throwaway unit test). Median of 12 learns a side, the two binaries run turn about, load average 5 to 9, test profile. Every learned plan, report and step count compared as the whole `LearnedPlans` printed with `{:#?}`: byte-identical on all five fields.

  | Field | Physics steps before | After | CPU before | After |
  | --- | --- | --- | --- | --- |
  | Pulse `07_Track` RAPIER | 328,295 | 253,877 (-23 %) | 1.07 s (1.03 to 1.14) | 0.91 s (0.88 to 0.96), -15 % |
  | 2048 `altima` RAPIER | 218,704 | 157,494 (-28 %) | 1.18 s (1.13 to 2.23) | 0.97 s (0.94 to 1.02), -18 % |
  | Pulse `06_Track` RAPIER | 242,388 | 149,233 (-38 %) | 0.76 s (0.73 to 0.83) | 0.56 s (0.53 to 0.58), -27 % |
  | Pulse `01_Track` PHANTOM | 88,992 | 55,979 (-37 %) | 0.35 s (0.33 to 0.36) | 0.27 s (0.25 to 0.29), -23 % |
  | 2048 `sol` RAPIER | 618,097 | 416,098 (-33 %) | 5.37 s (5.26 to 5.51) | 3.88 s (3.80 to 3.97), -28 % |

  Where the steps were before: on `07_Track` calibration 3,068, learning 158,562, verification 166,665; on `altima` 10,661, 86,131 and 121,912. Verification is half of a build and calibration 1 to 5 %. Measured and not done: the `pad` closure's `Vec` per tick (`malloc` and `free` together 0.2 % of the profile); caching the clearance test across read-back ticks (the whole test is 9 % of the remaining CPU on `07_Track` and 11 % on `altima`, measured by stubbing it, and only the ticks one verification hands on to the next would hit a cache). What is left is not repeated work: each other hull's first verification of the reference's plan (two laps per hull, per ring and per route), the ticks a learning pass rewinds over, and the rest of a verification once a lowering on the second lap has changed what the first lap is asked. The in-tree comparison is `cargo nextest run -p oag-raceplay --lib --run-ignored all --no-capture speed_plan_overlap`, which prints the wall time of both ways on `07_Track` and `altima` and asserts the plans equal.
- **What the `test-tail-3` pass measured (2026-11-13): the texture decoders.** The lead's batch gate put `gxt_ground_truth::every_shipped_gxt_parses_and_every_known_format_decodes` at 53 s and the 18 `omega_gnf_ground_truth` slices at 467 s summed. Both are `oag-texture` decode loops, so the win is in the decoder, with every file still decoded and every assertion unchanged. Measured with the test binary run alone (`--ignored --exact`), bash `time` user CPU, the old and the new binary run turn about, plus a scratch bench that decodes the same files and FNV-hashes every output byte (the hash is the identity proof; the bench is not committed).

  | What | Before | After |
  | --- | --- | --- |
  | `gxt_ground_truth` test alone, user CPU | 27.8 and 29.6 s (load 6 and 10) | 13.7 s (load 10); 20.4 s in the one run at load 17 |
  | The 9,910 `.gxt` decode in the bench: `PVRTII4BPP` (8,430 textures, 1,083 M texels) | 20.7 and 21.3 s (51 M texel/s) | 7.5 s (145 M texel/s) |
  | the same, BC1/2/3 (1,368 textures, 948 M texels) | 6.7 s (130 to 150 M texel/s) | 3.6 s (255 to 266 M texel/s) |
  | the same, all formats | 25.2 and 25.8 s | 11.1 and 11.3 s, hash `e73417b45a0585df` both |
  | `omega_gnf_ground_truth::data01_slice_1` user CPU | 11.75 and 11.59 s | 8.11 and 8.13 s |
  | The Omega bench (every 60th `.gnf` of `data01.psarc`), callgrind instructions | 17.58 G | 12.96 G (-26 %), same output hash |
  | `omega_normal_map_ground_truth` alone, user CPU | 18.4 s | 16.2 s |

  What changed, and why each is byte-identical. (1) `PVRTII4BPP` (`pvrtc.rs`): that decoder has since been replaced by one written from the Khronos specification ([pvrtc.md](../formats/pvrtc.md)), so its internals are not described here. (2) `Twiddle` (`gxt.rs`) scatters every column and row once per surface; `the_twiddle_tables_agree_with_the_per_cell_computation` holds it to the per-cell algorithm. `argb8888`, `rgb888` and the BC `blocks` walk use it (Argb8888 33 to 830 M texel/s). (3) `gnf::decode::untile_level` read a block per output block in raster order, which strides through each tile row's 1 KiB tiles and misses cache on every block (a `perf record` put 44 % of `omega_normal_map`'s CPU on the one load of a block's first byte); it now walks the file's own order, tile by tile, and copies each block into a run of eight in its output row. A level that stops short of a tile falls back to the block walk, which names the first missing block, so errors are unchanged (`a_short_level_names_the_same_missing_block`). (4) BC7 (`bc7.rs`): `read_indices` takes each index from the window by its absolute start (an add chain rather than a shift chain) and inlines into the mode-specialised decoder; a mode whose one index drives colour and alpha (all but 4 and 5, none of which rotates) interpolates the four channels in one multiply; `row_major_blocks` copies a block wholly inside the picture as four rows of four. `bc7_matches_the_spec_order_decoder_on_every_mode` still holds. Ground truth: the unchanged `gxt_ground_truth` and `omega_gnf_ground_truth` assertions pass, and the bench's output hash is identical before and after for every `.gxt` (`e73417b45a0585df`) and for every fourth and every sixtieth `.gnf` of `data01.psarc` (`5c1f2022d6b03986`, `d67e40cea44ab3b3`).

  `just test-data --full` under the gate lock on this branch (`OAG_REQUIRE_GAME_DATA=1`, other members building alongside, load 9 to 25): 12,363 passed, **suite 407 s** of 450, slowest test 59 s (`omega_normal_map`), against the lead's 466 s and 81 s at `f3a7469ba` under heavier load. The 18 `omega_gnf` tests summed 318 s (467 s), `gxt_ground_truth` 44 s (84 s). Wall time followed the machine's load more than the change, so the per-test user CPU above is the measure.

  Measured and not done: the hard-transition quads are now about a third of what is left of the `PVRTII4BPP` decode; a `smooth_quad`-shaped path for them needs the old `quad` kept as the test reference, for roughly 1.5 s of the test's 13.7. `omega_normal_map` is 19 % `untile_level` after the change; most of the rest is the shader and model build. The eliminator pace test (`hd_eliminator_hud_ground_truth`) is 106 s of user CPU over 12 races on four threads each, all simulation: no decoder work to remove, and the simulation must not change.
- **What the `test-tail-4` pass measured (2026-11-16): sim-only ticks and loads without art.** The lead's full run on `6d1f7ca35` (12,686 tests, load average about 19) took 506 s against the 450 s ceiling, with `hd_eliminator_hud_ground_truth`'s Novice pace test at 95 s. Two levers, both test-side, both used before: `Race::tick_sim_only` (the hash-identical step `tick`'s doc comment describes) for a test that reads simulation state, and `ribbon: true` for a load whose assertions read the setup, the loader report or the sim (the ribbon skips the `.rcsmodel` decode). A profile of the Elite pace test showed why they pay: 25 % of its CPU was `oag_fx::psys`, `exhaust` and `fat_line` work that a drawn tick does and a score race never reads, and about 20 % was the load's `.rcsmodel`, zlib and sound-bank decode. Measured with each test binary run alone (`--ignored --exact`, bash `time` user CPU), the old and the new binary turn about, twice; the load average at the start is in brackets.

  | Test or file | Before, user CPU | After, user CPU |
  | --- | --- | --- |
  | `a_novice_score_eliminator_reaches_its_target_at_about_the_originals_pace` (24 races) | 223.9 (45) and 188.3 (40) s | 117.0 (44) and 79.7 (20) s |
  | `an_elite_score_eliminator_takes_more_than_a_few_laps` (12 races) | 95.4 (63) and 62.1 (27) s | 46.2 (45) and 32.1 (18) s |
  | the other three loading tests of that file | 4.4 and 2.8, 3.5 and 2.2, 5.7 and 3.7 s | 2.2 and 1.4, 1.9 and 1.2, 2.5 and 1.6 s |
  | `pilot_assist_levels_ground_truth::titles_without_a_level_run_2048s_and_labelled_so` | 26.1 (11) and 25.7 (7) s | 10.4 (8) and 10.4 (6) s |
  | `omega_original_ai_ground_truth` (file) | 30.9 s (33) | 14.6 s (28) |
  | `vita_2048_original_ai_ground_truth` (file) | 111.9 s (25) | 61.6 s (22) |
  | `hd_ai_craft_laws_ground_truth` (file) | 31.0 s (20) | 14.9 s (19) |
  | `replay_ground_truth::omega_single_race_rebuilds_from_its_header_at_tick_zero` | 16.1 (14) and 14.7 (20) s | 11.4 (29) and 10.2 (12) s |
  | `replay_ground_truth::omega_time_trial_rebuilds_from_its_header_at_tick_zero` | 24.2 (13) and 22.1 (26) s | 27.4 (20) and 17.3 (15) s |
  | `spawn_heading_ground_truth::the_psp_pulse_pressing_carries_no_stale_slot` | 9.2 (15) and 9.1 (13) s | 6.3 (14) and 6.3 (11) s |
  | `spawn_heading_ground_truth::every_forward_hd_craft_slice_0_...` (one of eight slices) | 6.9 (15) and 6.8 (11) s | 3.0 (13) and 3.0 (10) s |
  | `speed_plan_ground_truth` (file; its two ring-plan loads) | 79.7 (42) and 76.8 (46) s | 72.0 (45) and 50.6 (45) s |
  | `ai_fork_split_ground_truth` (file; its 2048 run) | 4.2 and 4.3 s (43, 42) | 3.2 and 3.3 s |

  Alone, the Novice test went from 50 s of wall to 34 s in a 12-way run beside the Elite one, and the Elite one from 18 s to 9 to 13 s; user CPU is the yardstick because the load average was 5 to 60 during this pass. **The sum of the CPU these changes remove is about 300 s**; over the suite's 24 threads that is on the order of 12 s of wall, so this pass alone does not bring a 506 s run under 450 s (the same tree read 411 s on 2026-11-13 at a quieter load). What to take from the pass is the method and the guard below.

  **Why each change keeps its assertions.** `tick_sim_only` is the replay step of a reconciliation: the state hash after N of them equals the hash after N drawn ticks (`reconcile.rs`), and the eliminator's results board, which `assert_board_ranked_on_points` reads, is captured on a quiet tick too. All 36 pace races (24 Novice, 12 Elite) were run once with the drawn `tick` and once with `tick_sim_only` plus the ribbon, and every outcome (laps, tick the race ended on) is identical, so the medians the two tests assert are the same numbers. For `ribbon: true`, a `Setup` was compared field by field with and without it (a scratch probe, `{:?}` of each top-level field, 74 loadable tracks: Pulse PSP USA and EU (12 each), Pulse PS2 (16), HD forward and reversed (21), Omega forward and reversed (12), 2048 (1); Pure had no track by that name), and the state hash after 2,400 autopilot ticks on every title's default circuit in single race and time trial. **The ribbon is not neutral on Pulse.** `pulse_psp` is `vex_geometry && ...` in `oag-raceplay`'s `load`, and `vex_geometry` is false under the ribbon, so a Pulse PSP or PS2 load drops its track statistics and `finished_thrust.skill` reads 2.0 where the disc gives 4.0; `original_ai.rs` falls back on that skill. The Pulse-sourced tests (`ai_clean_lap_gate`, `ai_roll`, `ai_dekonstruct_black`, `ai_dekonstruct_symptoms`, `autopilot_original`, `speed_plan`'s Pulse loads, `ai_fork_split`'s 05_Track) therefore keep their art loads, and `replay_ground_truth` uses the ribbon on Omega only. On HD, Omega and 2048 the only fields that differ are view fields (`destroy_stations`, `intro_camera`, `intro_voice`, `hull_points`, `scenery_fx`, HD's `spu_vertex_lights`). Each changed file's printed output (the tables and medians its tests print) was diffed before and after: identical apart from thread ids, line numbers and timings. The Pulse-ribbon difference is a trap for any later "load without art" change: compare the `Setup` before trusting it.

  Measured and not done. `hd_env_probes_ground_truth::every_circuit_loads_probes_...`: its claim is that no circuit surface is tagged as reading a probe, which is vacuous without the track surfaces built. `trackfile_ground_truth` (PS2 export) and `spawn_heading_ground_truth`'s PS2 sweep read the track model itself (`loaded.track_model`). `omega_normal_map_ground_truth::omega_circuits_bind_the_normal_map_their_programs_decode`: its census is over the built art of 25 circuit models (`psp2::build`, in `oag-mesh`'s source), so only a parallel loop would help, which moves wall time and not CPU. **The Novice pace test does not split.** Its claim is the median over all 24 seeds, so no seed's race can be dropped or stopped early, and a race that ends is what `assert_board_ranked_on_points` reads; the 24 loads cannot be shared either, because the seed picks the roster (`load/roster.rs`) and the difficulty is part of the load. What is left of the test is raycasting (`oag_physics::collide::bvh`, 40 % of it) and, per load, the sound-bank ADPCM decode and zlib inflate (about 10 %); a run-time sim-only load switch in `oag-raceplay::load` would take that, and is still open.
- **What the `test-merge` pass measured (2026-11-16): disc tests that repeated one setup.** Nextest runs each `#[test]` in its own process, so a walk, a load or a flight is saved only when one test makes it once. Each row is the test binary run alone (`--ignored --exact`, `/usr/bin/time` user CPU; the 2048 walk is the whole `nextest` run of the filter, user CPU, compile already done), run two or three times; the load average at the time is in brackets. Wall time of a set that already ran in parallel did not move; the saving is CPU and so the contended suite.

  | Change | Tests | Before | After | Why the claim holds |
  | --- | --- | --- | --- | --- |
  | `psp2_rcsmodel_ground_truth` and `psp2_rcsmodel_material_ground_truth`: eight corpus claims fed by one walk of the 993 `.rcsmodel` (a `Claim` each) | 10 to 3 | 94 s user CPU (load 43 to 49) | 13 s (load 49 to 60); the walk test 15.7 to 17.1 s wall | Every claim keeps its assertions and messages (the printed census lines are identical); the crate's `it` binary went 181 to 174 tests and the skipped count did not change, so no `mod` line was lost. |
  | `magstrip_wire_hd` and `_2048`: the `every_craft...` guard probed the image instead of loading a full race to skip | 0 | HD 4.5 s, 2048 5.2 s (load 28 to 36) | HD 2.7 s, 2048 3.4 s (load 40 to 46) | A race load is 1.8 s of CPU. `fly` still loads and asserts the ribbon texture. |
  | `magstrip_wire_hd`: `every_craft...` folded into the hum flight (the audio and no-audio `Log`s were compared field by field in one run first: equal); hum voices checked on that flight's race; the pad, `none` and paused rumblers share one flight (their pad writes, tallies and counts were compared against three separate flights first: equal) | 6 to 4 | 24.7 s summed (load 24) | 16.8 s summed (load 30 to 34) | A `Rumbler` takes `&Race`; the proof is empirical. All its `tick`s run before the single `drain_cues`. The autopilot flight changes the simulation and stays alone, as does the wall run. |
  | `omega_held_loops`: the five cases over one settled race and one `Audio` | 5 to 1 | 14.6 s summed (load 27 to 34) | 3.0 to 3.1 s (load 23) | Each case first asserts the pool is back at idle, so a leftover voice fails the case that meets it. The five loop counts printed are the old ones. The race and the audio open were nearly all of each test. |
  | `split_hud`: the six HD two-view tests over three loads (one, two, three views) | 6 to 1 | 15.5 s summed (load 16 to 19) | 6.9 s (load 51 to 54) | Each claim that runs a race starts it from a clone of the two-view `Setup` (`Setup` is `Clone`). |

  Measured and not done. The two four-player `split_hud` tests (0.4 s each) share a load, but a fold saves 0.4 s. `magstrip_wire_2048`'s tests each take 3 to 5 s and share no flight. The thread estimates for these groups were 3 to 5 times too high for `omega_held_loops` and `magstrip_wire_hd` because they read the log at load 19; the loads, not the holds, were the cost.

  The groups left then, measured alone on a Ryzen 9 7900 (user plus system CPU; load 18 to 47): `omega_event_xp` was merged, two tests to one over one event load (the launch's award table is a check function on the load the finishing race uses): 7.4 to 8.0 CPU-s summed before, 4.6 after (load 18 to 24), 7.1 to 7.7 s summed wall before, 4.2 s after. Not merged, because the shared setup is under a second: `music_resume` (its survey is 87 ms on Pulse PSP, 37 ms on PS2, 11 ms on HD, so the triads share nearly nothing; the second-launch tests take 0.3 to 0.5 CPU-s each, whole), `ps2_source`'s two `PS2_IMAGE` loads (0.8 CPU-s a test), `now_playing`'s repeated Pulse time-trial timeline (0.9 CPU-s) and the Omega `Archive::open` that `psarc_script` and `omega_psarc` repeat (the five `omega_psarc` archive tests take 0.02 to 1.5 CPU-s each, reading every entry, and the open is a part of that).
- **Inflate unified on `flate2` (inflate-unify, 2026-11-06, Ryzen 9 7900, load 2 to 14).** PSARC and WAD blocks (`oag-formats`) and `.vpk` entries (`oag-disc`) inflate through `flate2`'s `zlib-rs` backend, like the PFSC sectors, so direct `miniz_oxide` 0.9 left the workspace (`cargo tree --workspace -i miniz_oxide` shows only 0.8.9: `png` asks for `flate2`'s default `rust_backend`, which keeps it in the tree; `flate2` compiles that backend in only when no zlib feature is on, and `zlib-rs` implies one). Direct measure: a scratch sweep that reads every entry of an archive through `oag_assets::psarc::Archive::read` and times the reads, release build. HD PSN (`data01` to `data04`, 6,678 entries, 2.24 GB): 4.18 to 4.31 s before, 2.94 to 2.97 s after (**-30%**; `perf stat` cycles:u 31.2 G to 24.1 G). HD Fury disc (`hdfury-ps3-eu-dec.iso`, seven archives, 11,671 entries, 4.1 GB; the corpus the earlier -9.3% was taken on): 9.2 to 10.5 s before, 6.7 to 6.8 s after at load 12 to 14 (**-27 to -35%**). 2048 `data.psarc` (18,431 entries): about 5.5 s to 3.9 s at load 4 to 9 (best of five each). `.vpk` (2048 base, patch and both DLC, 1,988 entries, 9.7 GB): 3.32 s to 1.54 s. `perf` of the old sweep: `miniz_oxide` inflate, match copy, Adler-32 and table setup were about 53% (HD) and 50% (2048) of it, the rest being the sweep's own hash. Share of a real load, after the change: a headless HD Fury race load (`--race --screenshot --ticks 1`, `target/debug/oag-game`) spends 10.4% of its CPU samples in `zlib_rs` (`inflate_fast_help_avx2` 7.9%); the same load before is about 18% by arithmetic from the sweep's 1.9 times faster inflate, not measured. The same load also spends 25% in `memchr_aligned` and `CharSearcher::next_match` (string searches): `InstanceFlags::DEBUG` in a debug build, gone since (`load-time.md`, "`memchr` and `CharSearcher` in a debug build"). Output identity: an FNV-1a hash of every entry's bytes, plus the error text of every failing entry, is identical before and after for 44 `.psarc` files under `data/extracted` (110,421 entries, 74 GB: HD PSN and PS3 update chains, Omega base and patch, 2048 base, patches and DLC), the seven Fury archives, all four `.vpk` files, and every Pulse and Pure WAD (12,789 entries). No shipped WAD sets the zlib bit (`docs/formats/wad.md`), so the WAD sweep does not exercise inflate; `decompress_zlib` is covered by the archive tests, which use real deflate output. Omega archives store almost nothing deflated and are unchanged within noise. `miniz_oxide`'s flags checked the Adler-32 and so does `zlib-rs`, and a truncated stream is refused by both: `a_block_is_inflated_only_when_its_whole_stream_checks_out` pins a bad checksum, a short stream and a block larger than its room all falling to the raw fallback.
- **Affected gating (2026-10-07).** `scripts/affected.py` selects the packages a branch changed since its merge base with `main` plus their dependents. Each of `oag-game`'s five test binaries links the whole crate, so a lane in `oag-mesh`, `oag-render` or `oag-fx` still selects most of the suite's time; the saving lands on lanes in the format, texture, UI and title crates.

### The byte readers at opt-level 0

Measured 2026-11-22 (Ryzen 9 7900, 24 threads). Per-test CPU is user + sys of the test process and its children, recorded by a nextest target runner (`CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUNNER` pointing at a script that runs the test and appends bash's `times` for it); `/usr/bin/time` is not installed on this machine. "Alone" is one test through `cargo nextest run -E 'test(=NAME)'`, at load 4 to 33.

`omega_normal_map_ground_truth::omega_circuits_bind_the_normal_map_their_programs_decode` was 16 s of CPU on 2026-11-13 and 243 s alone on 2026-11-22, the slowest test in the suite (469 s wall in a sliced lead run). `perf record -e cpu-clock:u` on it put 40 % of the samples in `oag_bytes::slice::u32_at`, `Result<[u8; 4]>::ok`, `Option<[u8; 4]>::branch` and `<[u8; 4]>::try_from` as separate functions: `oag-bytes` was the one decode-path crate missing from the opt-level 2 list above (it came after the list was drawn up, and the decoders moved onto its `u32_at` readers on 2026-11-14). The rest was `oag_rcs::gcn`'s instruction decode: every planner of a PS4 model build (`psp2::normal_map`, `uv_flip`, `water`, `snow`, `crowd`, `hull_colour`, `shield_lightning`) scanned the material file again, and a circuit's materials share files. A counting run: 60,504 scans of 895 distinct files, 12.5 GB decoded for 187 MB of input.

| Change | Test | CPU-s before | After |
| --- | --- | --- | --- |
| `oag-bytes` at opt-level 2 (`Cargo.toml`) | `omega_normal_map` census | 243 | 170 |
| | `gcn_ground_truth::patch_data05` | 46 | 25 |
| | `psp2_twin_blend_ground_truth` | 109 | 84 |
| | `omega_transparency_ground_truth::omega_mall_...` | 19.7 | 14.0 |
| `gcn::scan` memoised per model build (`gcn::memoised`, opened by `psp2::build_planned`) | `omega_normal_map` census | 170 | 48 |
| | `psp2_twin_blend_ground_truth` | 84 | 37 |
| | `omega_transparency_ground_truth::omega_mall_...` | 14.0 | 4.4 |
| `zone_preview`'s texel fingerprint hashes BC block levels as bytes, not their `Debug` text | `zone_preview_ground_truth::omega_zone_preview_...` | 40-48 | 3.7-5.6 |

The whole suite, both runs with the CPU runner: `just test-data --full` at `5c99bd4e2` (13,501 tests, load 17 at the start and 8 at the end, 36 minutes) summed **18,567 CPU-s**; `just test-data-affected` on the branch, which a root `Cargo.toml` change makes the full suite (13,493 tests; the 8 fewer are `main`'s later wreck unit tests, 0.2 CPU-s), summed **14,998 CPU-s** at load 8 at the start and 5 at the end: **-3,569 CPU-s, -19 %**. The `net_*` tests carry the `oag-server` build described below (386 CPU-s before in a fresh worktree, 224 after); without them, 18,181 to 14,774 CPU-s (-18.7 %). Both runs failed only the 11 BallisticNG and Unity tests whose workshop data is not on this machine. The slowest test went from `omega_normal_map` at 299 CPU-s to `hd_eliminator_hud_ground_truth`'s Novice pace race at 188 (pure simulation, unchanged); `omega_normal_map` read 70 in the suite. Besides the three tests in the table, the largest drops were Omega loads that build circuits through the memo: `psp2_refraction_only` 88 to 29, `hd_lineage_blend`'s two censuses 54 to 12 and 15, `omega_hud`'s laps per class 78 to 35, `pause_menu`'s Omega screens 103 to 67 and 76 to 43. Part of the 19 % is the quieter after-run: the simulation tail these changes reach only through its loads (`hd_eliminator_hud`, `ai_roll`, `ram`, `autopilot_original`, the Pulse PS2 track export) moved 1,028 to 943 CPU-s (-8 %), so the per-test table above, measured alone, is the attributable number. `[profile.quick]` lists its opt-level 0 crates one by one and `oag-bytes` is not among them, so `just test` now builds it at opt-level 2 as well; not measured.

`gcn::Program` no longer borrows the file (its `code` slice was never read), so `scan` returns a shared `Arc` and the memo holds one per file content for as long as a build runs; it is dropped with the build. The census tuple `(35012, 36196, 771, 413, 0, 0, 0)` and every other assertion are unchanged. The memo also serves an Omega race load, which builds its circuit through the same path. Proof the game is unchanged: one headless Omega time trial (`oag-game omega-ps4-eu.pkg --race --mode time_trial --no-audio --size 960x544 --ticks 600 --screenshot`, Tech De Ra, whose glass and cut-outs the memoised planners route) rendered by `main`'s binary and twice by the branch's: the three frames decode to the same RGBA bytes. Release builds were never at opt-level 0, so only the tests gain from the `Cargo.toml` line.

Measured and not done:

- `atrac9dec` at `opt-level = 3` (the thread's step 3): one `omega_wem` shard read 38-45 CPU-s at opt-level 2 and 37.5-38.6 at 3, within noise. `Atrac9Decoder::decode` itself is 53 % of the shard and `floor` 5 %; the decoder is vendored third-party code.
- `replay_timeline_ground_truth::omega_seeks_reproduce_a_pad_flown_race` (70 CPU-s): 47 % `zlib_rs` inflate and 4 % AES-XTS, the PS4 package's PFS blocks under the PSARC reads. A counting run: 1,338 PSARC entry reads, 5.1 GB for 2.25 GB of distinct entries; the 89 MB `data02`/`data03` entries are read twice per race load. Corrected in the next section: most of the "twice" is the test's own two loads.
- The `net_*` tests that spawn `oag-server` run `cargo build -p oag-net --bin oag-server` first. Its feature set is not the workspace test build's, so after any change below `oag-net` the first such test compiles that graph again (212 CPU-s for `net_hosted_ground_truth` in a fresh worktree; 43 CPU-s for a rebuild after another feature set had built `oag-server` in between). `cargo build --workspace --bin oag-server` does not match the test build's features either.

### Serial matrices, a second picture decode and the bank read twice

Measured 2026-11-23 with the same CPU runner, at load 10 to 35. Where load moved the CPU seconds more than the change, the number is `taskset -c 0-5 perf stat -e cpu_core/instructions/u` on the test binary (user instructions on the performance cores, run-to-run noise 0.1 %), two runs each.

| Change | Test | Before | After |
| --- | --- | --- | --- |
| One test per frame, the 0.67 s frame drawn once (5 `oag-game` runs to 4) | `hd_bomb_blast_ground_truth` | 1 test, 40-43 CPU-s, 38-40 s wall alone (290-328 s in lead runs under load) | 4 tests, 9-11 CPU-s and 10-11 s wall each, 39 CPU-s summed |
| One test per circuit, Talon's Junction forward loaded once | `hd_env_probes_ground_truth` | 60 s wall alone (204 s in a lead slice), 65 CPU-s with its Talon's Junction test | 17 tests, at most 9 s wall each; 65 CPU-s serial |
| HD and Omega idle-demo drives as two tests | `drive_ground_truth::an_idle_main_menu_launches_a_demo_*` | 1 test, 151 s in a lead slice | HD 36 CPU-s, Omega 75 CPU-s, separate |
| A model build decodes each material picture once (`psp2::picture_memo`) | `replay_timeline_ground_truth::omega_seeks_reproduce_a_pad_flown_race` | 389.1 G instructions, 46-50 CPU-s | 365.8 G (-6.0 %) |
| The event start's `ready` and `go` from one bank read (`oag_sound` `load_event_start`) | same | 365.8 G | 364.3 G (-0.4 %); both 43-44 CPU-s |

A split moves no CPU: the 16 probe loads summed 65 CPU-s serial in one test and 65 in 16 (88 when all 17 ran at once, which is contention on the shared cores, not cost). What it moves is the per-test wall clock under load, which the 300 s ceiling judges: one test of five GPU runs queued in series inside the four-wide `gpu-vram` group.

**The Omega double read was mostly the test.** A counting run (an `eprintln!` in `oag_assets::psarc::Archive::read`, with a backtrace above 8 MB) on the replay test: 1,400 reads, 5,132 MB stored. The test loads the race twice by design (`record`, then `race::replay::load_recorded` rebuilds it from the file), and one load read 2,569 MB stored, of which 307 MB were repeats. Of those, 200 MB were three Tech De Ra textures (two of 89 MB stored) that `psp2::emissive_add` and `psp2::normal_map` each read and decoded into their own per-planner map, and 75 MB were Omega's 37 MB event bank read three times: `load_countdown` once per cue (`ready`, `go`) and `load_wwise_cues` once. After both changes one load reads 2,321 MB stored with 59 MB of repeats: the bank's `load_wwise_cues` read, and entries of 1.0 to 2.8 MB, just over the read memo's 1 MB `MAX_ENTRY`.

`picture_memo::scoped` opens one memo per model build beside `gcn::memoised`; every planner that read a picture as `textures(path)` then `decode_material_texture` asks it instead, and each answer counts its `.gnf` form in the report again, as its own decode did. Proof: a headless time trial (`--race --mode time_trial --no-audio --size 960x544 --ticks 600 --screenshot`) on Omega (`omega-ps4-eu.pkg`) and on 2048 (`data/extracted/vita/PCSF00007`), base and branch binaries: the frames decode to the same RGBA on both titles, and the debug logs, sorted and with timings stripped, differ only in the read memo's line (Omega 2,766 to 2,756 archive reads, 2048 1,365 to 1,364).

Measured and not done:

- The `net_*` tests' `cargo build -p oag-net --bin oag-server`: 226 CPU-s in a fresh worktree (3 min 29 s user, 17 s sys, 33 s wall at load 10), and it recompiles third-party crates too (`serde`, `syn`, `tokio`, `ring`, `quinn`), as features differ across the whole graph. The `--workspace` test build already builds an `oag-server` (oag-net has integration tests), but with `oag-net`'s dev-dependency features `client` (`oag-raceplay/view`) and `test-cheats`. Running that one instead would test a lobby built like the client it re-simulates, so a divergence between a no-view and a view load would go unseen; the build stays.
- `autopilot_original_ground_truth` (180 s in a lead slice): splitting it made the suite slower on 2026-11-02 (above), and its Pulse loads keep their art (`test-tail-4`).


### Dependency decoders without debug assertions, and races that read no picture

Measured 2026-11-24 (Ryzen 9 7900: 12 cores, 24 threads). The yardstick is **user instructions per test**, not CPU seconds: with 24 hardware threads on 12 cores, a test's user+sys time moves by a factor of two with what else is running (the baseline below ran at load 21 to 76, the after at 12 to 52 and 27 to 40), and the instruction count does not (two runs of one test agree to 0.1 %). Each test runs under a nextest target runner (`CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUNNER`) that wraps it in `perf stat -x, -e instructions:u` and appends the test's name, children's user and sys seconds (bash `times`) and the instruction count to one TSV. Write `times` to a file (`times >"$tmp"`), never `$(times)`: a command substitution is a subshell and reports zero for its children, which cost the first baseline run 2,823 rows (nextest starts the priority tests first, so they were the heaviest). The tests of a family that took more than 3 CPU-s were also recorded with `perf record -e cpu-clock:u -F 499 --user-callchains` and the per-symbol samples summed across them.

| `just test-data --full` | tests | summed CPU-s | summed user instructions | load |
| --- | --- | --- | --- | --- |
| `main` at `1c818662f` | 13,970 | 8,129 | 75,482 G | 21 to 76 |
| the decoders, the pictures, `atrac9dec`, the GNF untile | 13,971 | 7,484 (-7.9 %) | 65,214 G (-13.6 %) | 12 to 52 |
| and the sim-only loads below | 13,971 | **7,164 (-11.9 %)** | **62,758 G (-16.9 %)** | 27 to 40 |

822 tests whose instruction count moved by under 0.5 % (8,114 G of work) read 871 CPU-s before and 862 after, a load factor of 0.989, so the load accounts for about 1 point of the 11.9 % and the work for the rest. All 13,971 passed in both after runs (the one failure of the first, `hd_ship_preview_ground_truth::ship_selects_hull_is_as_bright_as_the_original_on_both_paths`, wrote a still under a fixed `/tmp` path and passed alone; it now writes under `CARGO_TARGET_TMPDIR`). `check-test-budget` still reads the suite over 450 s on this shared machine (651 s on the baseline, 655 s and 715 s after, at load 12 to 76): its ceiling is judged on an idle one.

Where the heavy tests' samples went before (2.63 M samples, the 750 tests over 3 CPU-s, 5,280 CPU-s): libc `memcpy` and `memset` 12 %, inflate (`zlib_rs`) 11.7 %, ATRAC9 12 % (the decode 7.7 %, `unpack_frame` 1.9 %, the software `floor` 1.2 %), LZMA 4.9 %, BC7 and the GNF untile 5.1 %, ADPCM 2.2 %, three iterator chains 3 %, the physics raycast about 6 %.

| Change | Test (user instructions, before then after, `measure.sh`-style A/B on one tree) |
| --- | --- |
| `Cargo.toml`: `debug-assertions` and `overflow-checks` off for `atrac9dec`, `zlib-rs`, `lzma-rust2`, `lzma-rs-perf-exp`, `re_rav1d`, `symphonia-core`, `symphonia-bundle-mp3`, `rubato` | `mp4_movie::the_intro_cache_is_lossless` 237.5 to 43.0 G (-82 %); `binaural::the_hrtf_is_energy_neutral_ahead_and_beside` 91.0 to 23.5 G (-74 %, `rubato` alone); `gxp_ground_truth` corpus 163.9 to 117.4 G (-28 %); `omega_wem` shard 3 565.1 to 503.6 G (-10.9 %); `music_resume::pulse_ps2_resumes` 146.9 to 130.4 G (-11 %); `music_resume::hd_resumes` 49.0 to 44.1 G (-10 %); `trackfile::every_pulse_psp_eu_circuit...` 164.1 to 154.4 G (-5.9 %) |
| `RGBA` flatten: `Vec<[u8; 4]>::into_flattened` for `.into_iter().flatten().collect()` (8 sites), `replacer::decode_png` and `debug_tint::whitened_copy` fill a sized buffer | with the row above: `omega_transparency` 2048 DLC test 236.3 to 170.9 G (-28 %), `hd_opponent_variant` 313.7 to 253.8 G (-19 %), `replay_ground_truth::wipeout_2048_replays...` 147.1 to 106.0 G (-28 %) |
| `atrac9dec`: `round_half_up` (a truncating cast and one compare) for `(v + 0.5).floor() as i32` | `omega_wem` shard 3 503.6 to 484.4 G (-3.8 %) on top of the row above |
| `oag_texture::gnf::decode::untile_level`: `untile_tiles::<8>` and `::<16>` copy each block as a fixed-size array | `omega_gnf_ground_truth::data01_slice_0` 281.3 to 263.6 G (-6.3 %), `data04_slice_1` 219.7 to 207.8 G, `omega_normal_map` census 264.1 to 209.8 G (-20.5 %) |
| the field races, the grid readers and the sweeps load `load_sim` and start on `ViewSetup::headless()` | `autopilot_original::an_opponent_flies_its_autopilot_by_class_and_difficulty` 295.2 to 19.6 G; `hd_opponent_variant` 253.8 to 8.1 G; `split_grid` (each of two) 140.4 to 6.1 G; `ram` 657.5 to 512.0 G; `sol` Omega 83 to 43 G; `arena_beneath` Omega 72 to 35 G; `speed_plan` 61.9 to 44.4 G; `stall_rescue` 63.1 to 45.5 G; `difficulty_ground_truth` 134.8 to 105.0 G; `ai_roll` 783.8 to 713.5 G; `hd_original_ai` 21.8 to 0.6 G |

**Why the dependency change cannot alter what a player sees.** `[profile.dev.package.X]` reaches the `dev` and `test` profiles only; `release` and `dist` never built these crates with debug assertions or overflow checks, so shipped decode output is unchanged by construction and the tests now run the arithmetic a player runs. The crates are third-party code (`atrac9dec` is vendored) whose `debug_assert!`s are their own contract with their own tests. What stayed on: our own crates keep both (the simulation crates' overflow panics are a test signal), and `png`, `fdeflate`, `crc` and `bitreader` were measured with and without the override and moved nothing (`hd_opponent_variant` 253.8 G both ways, `campaign_cursor` 105.3 to 104.4 G), so they are not listed. The `hostile_real` and `catch_unwind` tests assert "returns a result, never panics", which wrapping arithmetic satisfies; none of them counts a panic from a decoder as the expected outcome (`rg catch_unwind crates/` reads a physics run in `omega_original_ai_ground_truth` and the music survey's own fallback).

**Why the rounding is identical.** `round_half_up` is `t - (x < t)` with `t = x as i32` (truncation toward zero, saturating, NaN to 0), which is `floor(x) as i32` for every `f64`: a unit test runs both over 600,000 values (random bit patterns, the i32 edges, NaN, both infinities, halves) and compares the `i32`. The `atrac9_ground_truth` census asserts exact counts of differing samples against FFmpeg, so one changed sample changes a number it pins.

**Why the sim-only loads give the same race.** `load` is `load_sim` followed by `load_view` (`crates/raceplay/src/load.rs`), and `load_view` takes the `SimSetup` and the modules by move and returns them unchanged: a test that reads only `loaded.setup` and `loaded.modules` and ticks with `tick_sim_only` is given the same simulation by `load_sim`, and `ViewSetup` reaches neither `RaceSim` nor the state hash. Unlike `ribbon: true` it keeps the Pulse track statistics (`finished_thrust.skill`), so the Pulse-sourced AI files can use it (this closes the thread's step 1b with no production change). Proof, per batch: the changed tests' printed output (lap counts, rolls, positions) diffed before and after, timings stripped, 173, 52 and 5 tests: identical except two timing lines and the `projectile_tilt` line below. And `view_independence_ground_truth`, which flies Pulse, HD and Omega for 400 full `tick`s each with a Bomb, a Mine and a Rocket laid and fired along the way, on `load` with its real view and on `load_sim` with a headless one: the state hash agrees at every tick. Tests that read `loaded.report`, the view's models, or the replay request were left alone: `projectile_tilt_ground_truth` printed `worst pose.up 0.9999998` with the real view and `0.99999976` with a headless one, because it reads `Race::bomb_model_matrices`, the drawn model's pose (its simulation values, the laid count and `worst offset`, were identical, and the hashes above agree), and `replay_ground_truth`'s recording needs the request the real view carries (17 of its 27 tests fail without it).

The heaviest families after the change, by CPU-s after (the 1,393-test unit bucket aside): `omega_gnf` 287 CPU-s, 2,953 to 2,775 G (`bc7` 3.7 % and `untile_level` 2.2 % of the heavy samples, tuned in `test-tail-3`; the per-block decode is the floor), `omega_wem` 244 CPU-s, 4,044 to 3,464 G (the decode itself is 8.2 % of the heavy samples, plus `unpack_frame` 2.3 %; the sample loop and the 256-point IMDCT are scalar `f64` that must stay sample-identical), `pause_menu` 210 CPU-s, 2,692 to 2,220 G (32 tests that load an Omega or HD race and draw it, so they need the view; inflate is 9.3 % of the heavy samples and is the read of a 2.3 GB-stored race, which `test-time-2` measured is not repeated inside a load), then `omega_transparency` 179 CPU-s, 1,018 to 794 G (19 circuits' PS4 models).

Measured and not done:

- libc is 12.8 % of the heavy samples (`memcpy` with `vmovdqa64` zmm stores, and `memset`). A frame-pointer build of `omega_normal_map` puts its callers at `Archive::read` (34 %), zeroed `Vec`s for the untile and the picture decodes (26 %) and the untile (18 %); the untile's share is the part changed above.
- `replay_ground_truth`, `replay_timeline_ground_truth` and the other Omega rebuild tests read about 2.3 GB stored per load: done in the next section (the recording load is a `load_sim` with the request attached by `ViewSetup::headless_on`; the rebuild under test stays whole).
- ATRAC9: done in the next section; what is left of `Mdct::run` (about 35 % of an `omega_music` song) is scalar `f64` butterflies, which SIMD intrinsics would speed up lane for lane with the same results; not done, they need `unsafe` and a per-architecture fallback.

### Races that read no picture, in the recordings, the field laws and the server

Measured 2026-11-25 (Ryzen 9 7900), by user instructions per test as in the section above. A full `test-data` run, every test, per-test user instructions and CPU from a nextest target runner:

| `just test-data --full` (14,025 tests) | summed CPU-s | summed user instructions | load (start, end) |
| --- | --- | --- | --- |
| `main` at `7ff5d5b32` | 7,490 | 65,760 G | 19, 9 |
| this branch | **6,700** (-10.5 %) | **59,114 G (-10.1 %)** | 14, 10 |

2,169 tests whose instructions moved by under 0.5 % (42,793 G of work) read 4,827 CPU-s before and 4,777 after, a load factor of 0.99, so the load accounts for about 1 point of the 10.5 % and the work for the rest. All 14,025 tests passed in both runs (the first after-run had one failure, `ppsspp_pack_ground_truth::pure_usa_keys` reading 4,565 textures for 4,567, which passed alone and in the second run). `main` itself reads 65,760 G where the section above's after-run read 62,758 G on the same 13,937 common tests plus 55: the games the `photo_mode`, `detonator` and `net_hosted` tests spawn count more instructions on the tree that followed it, so the yardstick for this lane is the run on `main` at `7ff5d5b32`, taken the same way (the section above's number would give -8.8 % on the 13,937 tests both runs share).

| Change | Tests (user instructions, before then after, one tree, `HEAD` against the edit) |
| --- | --- |
| the superseded GNF tile-config search returns early unless `OAG_SWEEP` is set (it prints only) | `gnf::search_tests::search_the_reduced_tile_config_space_against_multi_size_oracle_pairs` 377.6 G to 0 |
| `replay_timeline` and `replay` record on the simulation half and a headless view that carries the launch request (`ViewSetup::headless_on`) | `replay_timeline_ground_truth` 13 tests 1,042 to 416 G; `replay_ground_truth` 22 tests 1,326 to 911 G; the Omega tick-zero rebuilds of speed lap and single race, and the mode-swapped one, rebuild the simulation half: 417 to 109 G; a tampered replay and one without its events desync on it: 294 to 224 G. Every rebuild that has to reproduce stays on `race::rebuild` |
| Omega original AI, Omega lap counts per class, Eliminator pad stamps and pad steering, Pilot Assist walls, the pose-track respawn: `load_sim` | 39 tests 1,326 to 438 G |
| shield pools, launch boost laws, slipstream pad odds, two HD Eliminator scoring tests | 35 tests 1,476 to 965 G |
| Pilot Assist levels, the original fire law, opponent weapon odds, the pit-lane circuit, the energy turbo mod | 27 tests 806 to 254 G |
| the spawn-heading sweeps (the PS2 texture-set claim keeps the whole load) | 12 tests 622 to 291 G |
| `load_event_sim`: a 2048 campaign event on the simulation half | `vita_2048_original_ai` 18 tests 664 to 477 G; `vita_2048_campaign_progress` 8 tests 121 to 54 G |
| `oag_net::race::load` (the server's path) loads the simulation half on a headless view that carries the request, whether or not the build links a renderer | the `oag-net` suite, 105 tests: 1,535 to 870 G (the extraction tests record what the server reads, as `oag-server extract` does) |
| `atrac9dec`: slice-shaped IMDCT, the last two butterfly stages fused per span of eight, a four-byte `BitReader::peek`, no per-channel `format!` in the trace calls | 2,626 Omega `.wem` files, every PCM buffer hashed: all identical, 1,481 to 1,225 G (-17.3 %); `omega_wem` family 3,464 to 2,848 G, `omega_music` 1,793 to 1,509 G, `music_resume` 783 to 713 G, `atrac9_ground_truth` 467 to 410 G |

**Why the sim-only loads give the same race.** `load` is `load_sim` then `load_view`, which takes the `SimSetup` and the modules by move; `view_independence_ground_truth` compares the state hash at every tick of a Pulse, HD and Omega race between the two, and a scratch probe did the same for `ribbon: true` loads on all five titles (400 ticks, Single Race and Eliminator, equal at every tick). A test keeps the whole load where it reads a HUD, a drawn pose, a model, a livery, a sound or an effect counter, or where the load or the rebuild is the claim. The report lines a sim-only test reads are the simulation phase's (`SimLoad::report`): the `<StartBoost>`, launch-law, `Pilot Assist`, weapon-AI and `shield:` lines are pushed by `load_sim`, the gantry-clock and billboard lines by `load_view`.

**Why the ATRAC9 change moves no sample.** Every output word is the same IEEE `f64` operation in the same order (no fused multiply-add, no reassociation); `imdct::tests` runs the indexed LibAtrac9 loops beside the fast ones over random frames of 64, 128 and 256 samples and compares every output and overlap word by bit pattern, and the 2,626-file PCM hash above agrees before and after each step.

Measured and not done there, done in the next section: a Pulse PS2 game process spends 57 % of its instructions in `lzma_rust2` (the music threads, `race-music` and `menu-music`, and `boot-media`, read the soundtrack out of the CHD); `--no-audio` did not stop it, because the music state machine is what the `now_playing` tests read.

### Runs that look at the picture read no music and no sound bank

Measured 2026-11-25 (Ryzen 9 7900), as in the section above (per-test user instructions from a nextest target runner, full `test-data`, under the gate lock). `main` at `3e2fa14f6` against the branch:

| `just test-data --full` | tests | summed CPU-s | summed user instructions | load (start, end) |
| --- | --- | --- | --- | --- |
| `main` at `3e2fa14f6` | 14,050 | 6,983 | 59,677 G | 40, 42 |
| this change | 14,051 (one new test) | 6,604 (-5.4 %) | **55,389 G (-7.2 %)** | 33, 32 |

The control, 2,151 tests whose instruction count moved by under 0.5 %, reads 44,316 G before and 44,319 G after (CPU-s 0.979x); 342 tests moved, 4,292 G between them. Every test passes with its assertions unchanged.

**What it was.** `--no-audio` is a null output and nothing more: a game process under it still read and decoded the front end's loop and a race song on two worker threads, scanned every other disc and folder for the MUSIC page's pool, and decoded the race's sound banks. In a profile of one Omega pause-menu test the music threads were 41 % of the samples and a Pulse PS2 footer-hint test spent 54 % of its instructions in `lzma_rust2` on `race-music`, `menu-music` and `boot-media` (a PS2 song is 35 MiB of PCM read out of the CHD). `--no-audio` could not simply stop that: the now-playing, MUSIC-page and `sfx:` report tests read the state the decode produces.

**What changed.** Two switches, each one a test opts into. `--no-soundtrack` (`oag_sound::Audio::set_soundtrack`) makes `start_music`, `start_race_music` and the race launch's `race_music_fetch` read nothing, keeps HD's mix tables, and skips the pool scan. `--no-effects` (`oag_raceplay::Options::no_effects`) makes `banks_and_announcers` return empty banks, so no effect, voice, announcer or countdown cue decodes and the report carries none of their lines. Both are restart-safe arguments. The `oag-game`-spawning test files that read none of that pass both (55 files; `drive_ground_truth`'s MUSIC-page test keeps its soundtrack); the twelve files that read an `sfx:` line or a held voice (`sfx`, `sfx_weapon`, `countdown_voice`, `lap_messages`, `flyby_voice`, `wreck_voice`, `hd_destroyed_sound`, `omega_held_loops`, `medal_message`, `magstrip_wire_2048`, `magstrip_wire_hd`, `replay_audio`) keep `--no-effects` off, the music-reading ones (`now_playing`, `music_resume`, `omega_music`) are untouched, and so are `boot`, `render_bench` and `vita_2048_boot`. `trackfile`, `detonator` (its stage-table test reads `sfx:` lines and keeps them), `start_gantry_clock_inherit`, `hud_style` and `projectile_tilt` set `no_effects` on their view loads.

| Step | Saving |
| --- | --- |
| `--no-soundtrack` on the game-spawning tests (footer-hint, campaign-cursor and pause-menu families: 87 tests 3,768 to 2,734 G once the race launch's fetch is gated too, against gate-walltime-10's run) | 1,940 G over the 2,366 `oag-game` tests (18,312 to 16,372 G) |
| `--no-effects` on the same tests, the pool scan, and the one `--race` test that had missed the switch | 1,591 G more (`oag-game` 18,312 to 14,781 G in all, 3,531 G) |
| `--no-effects` on the five view-loading `oag-raceplay` families, and on the demo tests | 523 G (90 tests, 3,074 to 2,551 G; the demo tests are in this row and in the `oag-game` rows) |

The rows sum to 4,054 G against the 4,288 G measured over the suite; the roughly 234 G left over is the tests outside those A/B sets that moved (the 342 moved tests include the `oag-net` and sound unit tests) and run-to-run drift (the `net_hosted` server build varies between runs), not a further change. All three rows are against the `3e2fa14f6` baseline run.

Not changed: the `oag-game` tests that read the music state, the Omega `.wem` and GNF decode floors, and the mixer's per-tick work under a null output (another lane's).

**Measured and not done.** A decoded-hunk or decoded-track cache for the CHD (the three PS2 music reads would share it): a test run starts each process cold, so it would save nothing in the suite and add cross-test state. `boot-media`'s CHD reads for the boot movies (20 % of a PS2 footer-hint test) are the movie bytes themselves.

The next pass (2026-12-22, 96,818 to 89,033 G over 17,077 tests) is in
[`gate-wall-time.md`](gate-wall-time.md), "Where the lock goes, and what a disc run costs in
instructions": `no_effects` on the remaining view loads that read no sound. **A new test that calls
`oag_raceplay::load` and reads no sound sets `no_effects: true`**; one that reads only the simulation
calls `load_sim`.
