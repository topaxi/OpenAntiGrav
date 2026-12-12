# The web build

`oag-game` in a browser tab: WebAssembly (`wasm32-unknown-unknown`) drawing
through WebGPU, with no launcher. The page asks for a disc image, reads it in the
tab, and boots it. It boots Wipeout Pulse (PSP, EU) to the front end, walks the
menus with the keyboard and the mouse, and races, in headless Chromium at 60 fps
(2026-10-09). Wipeout HD (a 2.2 GB PS3 ISO, decrypted or encrypted with its key) races too, its circuit
loaded on a Web Worker while the loading screen draws (see "Threads"), in
headless Chromium and Firefox; Pulse PS2 (a 3.7 GB CHD) boots to Language
Selection, the image read a slice at a time. A Wipeout 2048 `.vpk` and the Omega
Collection's two `.pkg` files boot to their front ends ("Packages"). It plays sound: the effects on
every title, and Wipeout HD's MP3 music, through an `AudioWorklet` fed from a
Web Worker (see "Sound"); Pulse's and Pure's ATRAC3+ music plays too, decoded by
FFmpeg's `libavcodec` built as a module of its own the page loads on first use
(see "Codecs"). The PSP movies and 2048's play, decoded by the browser's WebCodecs; the PS2's
MPEG-2 and IPU and HD's Bink movies, and the PSP's and HD's movie sound, through
the same module (see "Movies"). It has
not been tried in a browser on a real desktop, on a phone, or with a gamepad.
"What is missing" lists the rest.

```sh
just web            # target/web/dist: dist profile (fat LTO) + wasm-opt -O
just web --dev      # a debug build, no wasm-opt: quicker to iterate on
just web --serve    # then serve target/web/dist on http://127.0.0.1:8000/ with COOP/COEP
```

One-time setup: the pinned nightly the threaded module is built with
(`rustup toolchain install nightly-2026-10-08 --component rust-src --target
wasm32-unknown-unknown`; `OAG_WEB_TOOLCHAIN` overrides the name, and the
script says which it wants), the `wasm-bindgen` CLI at the exact version
`Cargo.lock` pins (`cargo install wasm-bindgen-cli --version <v>`; the script
says which), `wasm-opt` from binaryen (any recent release; 130 is what CI
pins), and `node` for the codec module, whose build downloads its own compiler
(the wasi-sdk release) and FFmpeg's tarball, both checked by hash ("Codecs"). The rest of the workspace stays on the pinned stable toolchain; the web
build has a target directory of its own, `target/web-threads`, because its
flags rebuild `std` and every crate.

**The page needs cross-origin isolation.** The module's memory is shared
between threads, and a browser only creates shared memory on a page whose
server sends `Cross-Origin-Opener-Policy: same-origin` and
`Cross-Origin-Embedder-Policy: require-corp`. A plain `python3 -m http.server`
does not, and the page then says so instead of starting. `just web --serve`
runs `scripts/serve-web.py`, which sends both; `npx wrangler pages dev
target/web/dist` is the closer copy of the real host (it reads `_headers`).

The page shows the commit it was built from and that commit's date under the
picker (`947f59c 2026-11-30`), as the native launcher does: `scripts/build-web.sh`
writes them into `index.html` from the same sources `oag-net`'s `build.rs` reads
(`OAG_GIT_HASH`, then `git`; `OAG_BUILD_DATE`, then `SOURCE_DATE_EPOCH`, then the
commit's date). An unbuilt `web/index.html` says `unbuilt`.

The published folder is `index.html`, the licence files, `_headers`
(Cloudflare's, see "Hosting") and one directory, `pkg/<hash>/`, with everything
`index.html` loads: the page's own `main.js`, `worker.js`, `fault.js`,
`audio.js`, `audio-worklet.js`, `movie.js`, `avcodec.js` and `style.css`,
`oag_web.js` (the wasm-bindgen glue, 105 KB), `oag_web_bg.wasm` (21.8 MB,
2026-11-28), `oag_av.wasm` (the codec module, 764 KB, "Codecs") and `mods/` (the
official mods, "Official mods"). `<hash>` is the first 16 hex digits of the
SHA-256 of every file in that directory, and `build-web.sh` rewrites
`index.html`'s two references to name it, so those files can be cached forever
and a deploy never pairs a new page with an old script, module or mods.
`scripts/check-web-page.py` fails the build, and `just check-web` with it, when
`index.html` or a page script names a file outside that directory. A `--dev`
module is 20 MB; Cloudflare Pages refuses any file over 25 MiB, so the hosted
build serves its `.wasm` modules from an R2 bucket instead ("Hosting"). `scripts/build-web.sh` ends by running
`scripts/check-leakage.py --dir` over it, the same audit every other release
artifact gets. **It holds no game content.** The image the player picks is read
by their own browser and is never uploaded: the page has no server side, and it
makes no request after loading itself.

## How it is wired

- **Entry.** `crates/game/src/web.rs` is the `oag_web` example
  (`crate-type = ["cdylib"]`, `required-features = ["web"]`): the same arrangement as
  the Android library ([android.md](android.md)). It holds the `#[wasm_bindgen]`
  exports `mount`, `pick`, `inspect`, `start`, `add_mod` and (with `fault-test`)
  `fault_test` and the `prepare` ones ("Packages"), each one call into `oag_game::app::web`
  (`crates/game/src/app/web.rs`, built for wasm32 with the `web` feature), where the
  windowed `App` and the rest of `oag_game::app` are. For the files a player picked the
  page calls `mount(name, image)` for each, `pick(names)` for the one to open
  ("Packages"), `inspect(name, key)` for a disc key, then `start(name, log, key)`.
- **The image.** `oag-disc` opens an image through `oag_disc::mount`: on
  native that is `std::fs::File` and nothing changed; on wasm it is a cursor
  over a `Blob` the entry point registered under `/web/<file name>`, which is
  the path the run is then told. The CHD, raw-ISO, `.vpk` and PS4 package
  readers, and the container sniff, go through it, and a package finds the patch
  beside it through `oag_disc::mount::files_in` (natively the folder, on wasm
  every other registered file); the rest of the engine keeps its path-based
  shape. A `Blob` is any synchronous random-access reader. The page hands `mount`
  one of two: a reader that fetches slices of the picked `File` on demand
  (`web_image::Sliced`, below), or, as a fallback, the whole file as a
  `Uint8Array` copied into the module's memory.
- **Reading in slices.** The disc readers are synchronous, and on the
  page's thread, which may not wait for a promise, `File` only reads
  asynchronously. What reads it synchronously is a synchronous
  `XMLHttpRequest` on a blob URL of `file.slice(offset, offset + length)`
  (`slicedReader` in `web/main.js`), with the response as text in the
  `x-user-defined` charset, one char per byte: the only binary response a
  synchronous request on a page may have. No `Range` header is involved
  (support for it on blob URLs varies), no cross-origin isolation is needed,
  and no byte leaves the tab: a blob URL names memory the tab already holds.
  `web_image::Sliced` in `crates/game`, one per picked file, puts a block cache
  in front of it (the page's thread and a worker each their own, `Shape` in that
  file; least recently used dropped first), and a long read is fetched whole and
  bypasses it. The page probes it
  once before boot: a 64 KiB slice from the middle of the file, compared byte
  for byte with the same slice read the asynchronous way; on a mismatch or an
  exception it falls back to the whole file in memory, logs that at warn, and
  boots anyway. `?read=memory` on the page's URL takes the fallback on
  purpose. A synchronous request on a page's main thread is a deprecated API
  (browsers warn, none has removed it); if one does, the probe's exception
  drops that browser back to the in-memory path rather than breaking it. A
  `.pkg` or `.vpk` does not fall back: the page refuses it by message instead.

  **A worker reads differently.** A race load runs on a Web Worker ("Threads"),
  where the page's reader object does not exist: `web/worker.js` gets the
  picked `File`s with its start message and puts its own reader for each at
  `oagImageReaders[name]`, `FileReaderSync.readAsArrayBuffer` on a slice, which
  a worker may call and which hands the bytes over as they are. Each thread
  finds its realm's reader on its first read of a file. The page's
  thread only ever `try_lock`s it and reads past it while a worker holds it
  (a contended lock would trap there, below).

  Measured in headless browsers on the HD ISO, 64 reads of 1 MiB spread over
  the file (2026-10-09): Chromium 153 57 MB/s warm (34 cold), Firefox 155
  350 MB/s, WebKit 26.6 287 MB/s, all byte-identical with the asynchronous
  read. `?log=debug` logs every fetch once the game has started
  (`web: image fetch at ...`, with the file's name). Pulse PSP,
  from the pick to a race on Moa Therma White, made 84 fetches, 8 of them in
  the race load and none once it finished; the race ran at the 60 fps cap, and
  its load reached its last stage after 1,328 ms against 989 ms held in memory
  (a debug build). HD to its front end: 131 fetches, 131 MiB.

- **The main thread, not a Web Worker.** The game itself stays on the page's
  thread because winit cannot run in a worker: its web event loop calls
  `web_sys::window()` and panics without one (`only callable from inside the
  Window`, winit 0.30.13), and `WindowAttributesExtWebSys::with_canvas` takes an
  `HtmlCanvasElement`, never an `OffscreenCanvas`. Running in a worker means
  driving `App` without winit. The race load moved to a worker instead
  ("Threads"), which is what keeps the page responsive while a race loads.
- **Workers for the race load, the race music and the mix.** The race load
  (`oag_raceplay::LoadWorker`) and the soundtrack fetch
  (`oag_sound::MusicFetchWorker`, and the front-end music's `menu-music`
  job since 2026-10-19, [music threads](../architecture/music-threads.md)) are
  `oag_thread::Task`s, each a Web Worker
  here; the mixer's render-ahead loop is a third, for as long as the page
  lives ("Sound", "Threads"). The other
  places the desktop build moves work onto a thread still run it inline on
  wasm, behind `cfg(target_arch = "wasm32")`: the race scene build
  (`race_build::BuildWorker`, which is GPU work and wgpu's web types belong to
  the page's thread), dropping a parked race (GPU resources again), and the
  boot's media (`boot::worker::MediaWorker`; a movie's open is a demux, and its decode
  is the browser's own and asynchronous, so it has nothing slow to move). A CHD read is serial when `available_parallelism`
  fails, which it does here. The circuit-length worker uses `std::thread`, which
  this target refuses even with atomics, so it fails to spawn and logs it, as it
  would on any machine that refuses a thread.
- **Time.** `std::time::Instant::now` panics on this target, so the render-side
  crates (`oag-game`, `oag-raceplay`, `oag-present`) use `web_time::Instant`,
  which is `std::time::Instant` itself on native and `performance.now()` here.
  No simulation crate reads a clock at all.
- **The GPU.** WebGPU hands out its adapter and device through promises, and
  the page's thread may not block on one, so `start` awaits
  `gpu::web::prepare` (the same descriptor the desktop asks for) before the event
  loop exists and `Gpu::new` takes the result. The browser picks the adapter, so
  the RENDERER row offers nothing. `EventLoopExtWebSys::spawn_app` hands the loop
  to the browser, which drives every frame from `requestAnimationFrame`; the
  present mode is `Fifo`, the only one a canvas offers.
- **The canvas.** The page owns `<canvas id="oag-canvas">` and its stylesheet
  sizes it to the tab. The window attributes drop the settings' window size and
  fullscreen on wasm: winit's web backend writes a requested size into the
  canvas's CSS, which drew a 1920x1080 canvas cropped to the corner of a smaller
  tab, and browsers refuse a fullscreen request made outside a click.
- **Shaders.** Chrome compiles WGSL with Tint, which enforces WGSL's uniformity
  rules where naga (the desktop's compiler and `oag-shader-check`'s) lets some
  through. Twice a race has been black in a browser with every build and test
  green. The first: the mesh shadow term sampled with `textureSample` inside a
  non-uniform branch; it is `textureSampleLevel(.., 0.0)` now, the same texel on
  a one-mip map. The second, on Chromium 154 (upgraded here 2026-10-12; 153
  raced on 2026-10-09 and 10, not re-run against today's shader, so the version
  that began rejecting it is unconfirmed): `textureSample must only be called
  from uniform control flow` at `zone_glow`'s four band reads. `lit_texel`
  carries `@diagnostic(off, derivative_uniformity)` to say a flat varying
  keeps a 2x2 quad together, but the attribute covers only the function it is
  written on, and this Tint judges a callee's fetch against the callee. Tint
  stops at the first such error, so the next one showed only once that was
  silenced: `zone_sample` and `sample_at_slope_level` the same way. All three
  carry the attribute now (`crates/mesh/shaders/zone.wesl`, `texture_lod.wesl`;
  native stills of HD Zone, an HD single race, Pulse single race and Pulse Zone
  are byte-identical before and after). **A function that samples with implicit
  derivatives (`textureSample`, `dpdx`, `dpdy`) and is reached from `lit_texel`
  past its `holo` early return needs the attribute itself.**
  `just check-web-shaders` is what finds the next one; see "Verifying it".
- **Logging.** The console, through a small `log` sink in `web.rs`: `warn` and
  above from everything, `info` from this project's own crates. `?log=debug` or
  `?log=trace` on the page's URL widens it, which is how the loader reports
  are read here. There is no log file.
- **Settings and records persist; ghosts do not.** `settings.toml` and
  `records.toml` (best laps, last results, campaign medals) are read and
  written through `oag_game::profile`, which is `std::fs` and
  `dirs::config_dir` on native and the page's `localStorage` on wasm: one item
  per file, keyed `oag:/config/oag/<file>`. `localStorage` is synchronous,
  which those callers' shape needs, and holds a few MiB per origin, far above
  the size of the two files. A language picked on one load is the language the
  next load boots in, Language Selection skipped (headless Chromium,
  2026-10-09). Records go through the same seam and were not exercised in a
  browser. Ghosts (binary files in a directory) and pilot files still hit
  `std::fs`, which returns `Unsupported` here, and each degrades as before:
  nothing kept between reloads. The storage is per origin, so a local serve and
  `play.oag.topaxi.com` keep separate profiles.
- **A disc key.** An encrypted PS3 `.iso` needs its key, which the page cannot
  find beside the picked file (see "Disc keys"). It takes the key as a `.dkey`
  or `.key` file (dropped with the image, dropped alone, or picked in the key
  box that appears when an image needs one) or as pasted hex digits.
- **The page.** `web/` is plain HTML, CSS and one ES module, no bundler. A plain
  `<input type="file">` is the way in, in every browser. Where
  `showOpenFilePicker` exists (Chromium), a second button keeps the file's handle
  in IndexedDB, and the next visit offers "Play <name> again", which asks the
  browser for read permission again rather than re-picking. The page hides
  every element carrying `hidden` with `display: none !important`: an author
  `display` rule otherwise outranks the browser's own, which once drew that
  button empty beside the other two with nothing to replay.

### The page's stack

The page's thread runs on the stack the linker lays out at the bottom of the
module's memory, below its data, with `__stack_pointer` starting at its top. Its
size is the link argument `-zstack-size`; without one it is 1 MiB, where a
native main thread on Linux has 8 MiB. `build-web.sh` links **8 MiB**
(`stack_size`), the native figure. A worker's stack is set in `web/worker.js`
(below).

**What happened when it was 1 MiB** (2026-11-10, the nightly of `1aacef762`,
deployed as `pkg/616e98a94ed1f513`). Every Pulse PSP boot stopped right after
`renderer: webgpu:` in Chromium and Firefox alike, on a hardware adapter or a
CPU one: the boot's call chain needed about 1.35 MB of stack in the `dist`
build, fat LTO having inlined `Stage::race` into `App::open_with`
(`open_with` 813 KiB, `oag_web::run` 398 KiB, `resumed` 105 KiB, read off the
modules' function prologues). The overflow ran below address 0, which traps as
`memory access out of bounds` (Chromium) or `index out of bounds` (Firefox). A
trap is not a panic, so the panic hook never saw it, and it left the stack
pointer where it was: every later callback trapped too, the first of them
wasm-bindgen-futures' task queue, whose closure shares code with a `GpuError`
callback and so is named for one in the console. There was no GPU error. The
`dev` build did not overflow and booted, which is why a `--dev` walk showed
nothing.

Three things now stand in its way:

- **The stack and the frame.** 8 MiB, and `Stage::race` is `#[inline(never)]`
  (the `RaceStage` it builds, about 350 KiB, sits on the stack before it is
  boxed), which takes `open_with` out of the largest frames.
- **The build fails on it, with no disc.** `scripts/check-wasm-stack.py` reads
  the built module: the stack pointer must start at the linked size, and no
  function's frame may be over an eighth of it (1 MiB). `build-web.sh` runs it
  before `wasm-opt`, so the Pages job, which has no image, refuses to publish a
  module that fails it. What each half catches: the stack-pointer check, a
  build whose `-zstack-size` did not take (the module of `1aacef762` fails it);
  the frame check, one frame growing past 1 MiB, about 30 % over today's
  largest (766 KiB). The old 813 KiB `open_with` frame would pass the frame
  check at this stack size. Neither measures a call chain's depth, so the walk
  below is what proves a boot.
- **A trap reaches the stopped page, and nothing enters the module again.**
  `web/fault.js` wraps the instance's exports (`WebAssembly.instantiate` is
  patched before the glue calls it), so a trap there stops the module: every
  later frame, key press, resize or promise returns without running wasm, and
  its workers and audio context are ended. The first trap is shown through the
  page's one report ("Troubleshooting"), with its message and wasm offset,
  instead of a frozen last frame. The old module behind the new page showed
  "OpenAntiGrav stopped", `memory access out of bounds`, the offset.

`web-screenshot.py` prints each uncaught error's stack (function names survive
in an `OAG_WEB_NO_OPT=1` build) and **exits non-zero on any**; it used to print
three traps under a zero exit. After the fix, the Pulse PSP EU boot to Language
Selection and on to ENTER YOUR NAME ran clean in headless Chromium 154 and
Playwright's Firefox (build 1572), `dist` build, no page error, and the walk in
"Verifying it" raced at 60.2 fps in Chromium. **A worker's stack is not
covered by a guard**: wasm-bindgen allocates it from the heap, so an overflow
there corrupts memory instead of trapping. Measured with the `worker-stack` fault
("Troubleshooting", "Reproducing every message") at wasm-bindgen's default size:
64 KiB frames on a worker overran its stack into the audio mixer's worker, which
then trapped on `memory access out of bounds` inside `Ahead::spawn`, so the page
reported a trap in a thread that had done nothing wrong. `web/worker.js` now
passes `thread_stack_size` of 8 MiB (`STACK_BYTES`), the page's own: more
headroom, not a guard, and no worker's real depth was measured (the same hook
still overruns 8 MiB at 128 such frames). A canary that detects an overflow
needs a raw pointer write, which this workspace denies (`unsafe_code`); open.

### Disc keys

The page asks the module, before booting, whether the image needs a key
(`oag_web::inspect`, which calls `oag_disc::ps3_probe::probe`, the one check the
desktop launcher's drop path shares). A plain image, a CHD and a decrypted PS3
dump are `ready` and ignore any key given; an encrypted PS3 image is `missing`,
`malformed` or `wrong` until a key opens it, and the page says which in plain
words under the picker. "Opens" is `ps3_crypt::unlock`'s own oracle (every
target file reads as its magic), not a format check alone.

- **Three ways in** (headless Chromium 153, the encrypted HD image, dev build,
  2026-10-09; each reached the front end): both files dropped on the page at once
  (a small file, 256 bytes or fewer or named `.dkey`/`.key`, is the key, the
  larger one the image; dropped alone either is held until the other comes), the
  key file input shown when an encrypted image is picked without a key, and the
  hex typed or pasted into the field beside it (Enter or "Use this key"). The key
  box, the saved-keys list and the file inputs are real controls: Tab reaches
  them, the file inputs are visually hidden and not `display: none`, and the page
  has no horizontal overflow at 390 px.
- **The key reaches the engine as a file.** `start` mounts it at
  `<stem>.dkey` beside the image in `oag_disc::mount`, which is the first place
  `ps3_crypt::find_keys` looks, so `DiscImage::open` finds it with no web branch
  and the race-load worker finds it through the shared mount table with no
  message of its own. `find_keys` reads a sibling through
  `oag_disc::mount::read_all` (a file natively, the blob here); the keys
  directory is still `std::fs`, which is nothing on the web.
- **Remembered per disc, never by name.** On a good key the page writes the key's
  hex to `localStorage` under `oag:diskey:<serial>` (the serial reads through the
  encryption: `BCES-00664` for HD EU), unless the "Remember" box is cleared. Any
  later pick of an image with that serial, whatever its file name, finds the key
  itself (checked: boot, reload, pick again with no key, front end drawn), and a
  stored key that no longer opens its disc is dropped. The picker lists every
  saved key by serial with a Forget button. The key stays in this browser's
  storage for this origin: it is never sent, logged or put in a URL.
- **Cost.** Decryption is software AES, wherever the read happens. The race
  load reads on a worker, so the page stays responsive: HD's first event reached
  `CraftsBuilt` after 5,988 ms on the encrypted image and 2,575 ms on the
  decrypted one in the same dev build (one run each; the desktop's release build
  measures no difference, see [installing](../overview/installing.md)). The
  boot's and the menus' reads still run on the page's thread and decrypt there:
  the longest gap between animation frames after the pick was 2.0 to 4.0 s on
  the encrypted image (five runs) and 0.8 to 3.0 s on the decrypted one (two
  runs) in dev builds on a loaded machine, so the difference is not separated
  from the noise. Not measured on the `dist` build.
- **One mount per file.** The page calls `mount` once for each picked file;
  `inspect`, `start` and a retry after a wrong key name it and reuse it, because
  an in-memory image (`?read=memory`) is a copy in the module's memory, which
  never shrinks, and a second registration would hold the image twice.
- **Also dropped alone, in either order.** The decrypted ISO dropped alone boots
  to the front end; the encrypted one dropped alone shows the key box; a key
  dropped first is held and the image dropped 1.5 s later boots (all headless
  Chromium, dev build). Tab reaches the file inputs, "Choose, and remember it"
  and each Forget button; Enter on a Forget removes the stored key (checked,
  `localStorage` read back) and the next pick of that image asks again; Enter in
  the hex field submits it (a wrong key gives the "does not open" line). At
  390 px `#picker.scrollWidth` equals its `clientWidth`.

### First-run defaults and the options pages

**Chosen, not measured.** With no `settings.toml` in `localStorage` (a first
visit), `oag_game::settings::web::first_run` starts light: frame limit 60,
anisotropy off, shadows off in every title's render profile (the type's own
default is already `off`; HD's profile does not override it). A saved profile,
the maintainer's included, keeps what it holds: a file written before this has
240 and 16x as canonical values and is never rewritten. Dynamic resolution is
not turned on.

The render target is held to **720 lines** on the web **by default**: only while
render scale is at its default, 100 (a player cannot tell 100 picked from 100
untouched, so 100 is the capped value; 125 and up go past 720, 50 and 75 below it, as on a desktop). The options row has no help line to say so, so this page does (`settings::web::render_target`, used by every
`target_size` caller, width scaled by the same factor): a 1920x1080 surface logs (at `debug`)
`render target 1271x720 for a 1920x1080 surface`, and the race held 60.4 fps in
headless Chromium (2026-10-09). The surface is in physical pixels, so a phone does
reach the cap: with a real `devicePixelRatio` (`web-screenshot.py --dpr`, headless
Chromium, 2026-11-26) an 844x390 page at 3 has a 2532x1170 canvas and a 960x544
page at 2 a 1920x1088 one, both drawn at a 1271x720 target. (An earlier reading
that the surface is in CSS pixels came from Playwright's emulated ratio, which
leaves the canvas backing at CSS size while pointer positions are scaled, so
every tap misses. No browser does that.) Choosing a
render scale other than 100 lifts the cap. At the
60 limit the game's own overlay (`graphics.perf_overlay = "fps"`) read `60 FPS
16.7 MS` in a race, and the same at a limit of 120 (the page's animation frames
cap it), so 60 does not halve the rate.

The options pages drop VSYNC (a canvas only offers `Fifo`) and MONITOR
(`settings::web::HIDDEN_ROWS`, `Definition::drop_settings`). WINDOW MODE stays
as Windowed/Borderless, the second being the browser's Fullscreen API
(`oagFullscreen` in `web/main.js`; a menu press is the user gesture, checked in
Chromium). Escape or F11 leaves fullscreen without the game seeing the key, so
the page records `fullscreenchange` and the game polls it once a frame, sets the
mode back to Windowed, saves it and re-seeds the open row. WINDOW SIZE is
replaced on the web by CANVAS SIZE (`display.canvas_size`: `fit`, the default,
or a size in CSS pixels): a page has no window, and a size value that means
"fit" cannot live in `display.window_size`, which every desktop row shares. It is
dropped on a desktop. (A desktop `settings.toml` is not given the key: it is skipped when
serialising off the web.) On the web the WINDOW MODE row reads WINDOWED and
FULLSCREEN (`relabel_choice`; the stored value stays `borderless`). The
fullscreen row is a browser request: Chromium and Firefox honour it from a
key or a click on the menu (headless, 2026-10-09), a gamepad button is not on
the user-activation list so a pad alone cannot enter fullscreen, and a click
on a row while fullscreen lands where that layout puts it. winit's own size request is not used (it cropped the
canvas); the page sets the canvas's CSS and the surface follows.

The language picked on first boot is saved the frame it is picked, not when the
menus open (`session/frame.rs`): a quit from the title screen, which reloads the
page, used to skip the save and ask again. Checked across a reload in headless
Chromium with English and with French.

### Quitting

QUIT (or escape at the root of the menus) ends the event loop, and before
this change that left the last frame frozen on the canvas with no way back
short of reloading by hand (headless Chromium, escape on the title screen:
the title still on screen 9.5 s later, the picker hidden). Now the quit path
calls the page's `oagQuit` (wasm only, `gpu::web::quit`, from
`about_to_wait`) and the page reloads itself, which shows the picker, and
with a remembered handle the one-click "Play <name> again".

A reload and not a second `start` in the same page, on purpose: winit's web
backend leaves the first loop's canvas listeners and its `spawn_app` state in
place with no way to tear them down, `oag_gpu::init_buffer`'s registered
queue and the device in `PREPARED` are one-per-page, and wasm linear memory
never shrinks, so a second run would sit on top of the first one's peak. The
reload costs nothing in saved state: settings and records are written to
`localStorage` synchronously as they change (`profile.rs`), so there is
nothing left to flush. Measured on a Pulse PSP image: boot, title, escape,
picker visible, pick the image again, the front end draws (a dev build, the
walk in `web-screenshot.py`'s style with a second pick). Native quit is
unchanged. Errors still go through `oagFatal`, never through a reload.

### Leaving mid-load

Reloading or closing the tab while a race loads used to panic in Firefox:
`winit-0.30.13 .../web/event_loop/runner.rs:683` "RefCell already borrowed".
The load then ran on the page's thread, its reads were synchronous requests,
and Firefox runs a nested event loop inside one that delivered `pagehide` to
winit while a winit handler was still on the stack. Reproduced in headless
Firefox 155 by reloading one second into an HD race load: 2 of 2 runs panicked
(2026-10-09, `web-screenshot.py --browser firefox --reload 51` on the walk in
"Verifying it").

Two things now close it. The race load reads on a worker, so the page's thread
is not inside a synchronous request while it loads (0 of 2 on the threaded
build). And `web/main.js` registers a capturing `pagehide` listener before the
game starts that stops the event reaching winit while a synchronous read is on
the page's stack, which the menus' and the boot's reads still are: with only
that listener and the old inline load, 0 of 2. Nothing is lost by winit missing
that one `pagehide`: the page is going away, and settings and records are
already in `localStorage`. A worker still running when the page goes is
terminated with it. Reloading during the boot's reads did not reproduce the
panic either way (0.3 s and 0.6 s after the pick, Firefox).

## Gamepads

A pad reaches the game through the browser's Gamepad API by way of gilrs's web
backend. Two things differ from a desktop:

- gilrs holds no state for a button or an axis until it first moves, so a pad's
  capabilities (face buttons, stick axes, d-pad), which a desktop reads to tell a
  pad from a keyboard's joystick interface (`oag_input::prompt::is_gamepad`), all
  read zero on a pad nobody has touched yet.
- The Gamepad API lists game controllers only, so that check has nothing to
  filter there.

A pad that comes through the browser therefore counts as mapped from the start
(`mapped` in `crates/input/src/pad.rs`, tested by
`a_browser_pad_counts_before_it_is_touched`). Without that, a pad pressed for the
first time was dropped, and the press with it.

Checked in headless Chromium with a scripted Gamepad API pad (the press switches
the controlling slot; 2026-12-07); not tried with a real pad in a browser.

## Packages

A Vita `.vpk` and the PS4 base and patch `.pkg` open in the page. The player
picks (or drops) every file at once: the base `.vpk` with any patch and DLC
`.vpk` of the same game, or both `.pkg` files. `pick` answers which to open by
the rules the desktop's chooser lists rows by (`oag_game::web_pick::primary_of`
over `oag_source`'s `is_listed` and `is_listed_ps4_package`: a `.vpk` patch or
DLC is never a row, a PS4 pair opens as its base, and Omega's base opens with
no patch at all), and the
package readers then pair the rest by `TITLE_ID` exactly as on the desktop
([Vita packages](../formats/vita-package.md#vpk),
[PS4 packages](../formats/ps4-package.md)). A patch picked after its base was
refused opens the base: the base is still mounted.

Two refusals have messages of their own ("Troubleshooting"):

- `package-pair`: a PS4 patch alone, or another PS4 title's base without its
  patch. **Omega's base alone is accepted** and boots as an older build
  ([Omega status](../formats/omega-status.md#the-base-package-alone-2026-11-30-omega-base-only));
  it starts at once, so a patch has to be picked in the same go.
- `vita-pkg-encrypted`: a Vita `.pkg`, PFS-encrypted
  ([your own images](your-own-images.md#wipeout-2048-vita), which the message
  links).

**A `.vpk` with a deflated entry past 1 GiB is prepared before the game starts**
([Vita packages](../formats/vita-package.md#compressed-sets-are-indexed-once)):
the page starts the one pass on a Web Worker (`prepare`, `prepare_poll`,
`app/web/prepare.rs`), shows the percentage and a Cancel button, and then boots.
The seek index is held in the module's memory (73 MB for the four test files)
and saved in IndexedDB (`oag-web-index`), so the next visit skips the pass; a
browser that will not keep it only pays the pass again. Checked in headless
Chromium on the deflated test set (2026-12-11, `dist` build): the base alone
(1.66 GB, `data.psarc` deflated) was indexed in 6.7 s at a load average near 12
(29.0 s near 30) and reached the title screen; after a reload the saved index was used and no
pass ran; with all four files, Cancel left the picker, picking again finished
the pass and reached the title screen. Not tried in Firefox.

Nothing is extracted or held whole: each read is a slice of a file. Measured in
headless Chromium (2026-11-28) from the pick to the shot, in two parts that do
not overlap: the page's thread (a `File.prototype.slice` counter, which sees the
reads made before the game starts too) and the Web Workers (the sum of the
`?log=debug` lines `web: image fetch at ..., on a worker`).

| Files picked | Reached | Read, page + workers |
| --- | --- | --- |
| 2048 base `.vpk` (1.68 GB, from `scripts/make-test-vpk.sh`) | title screen, 91 s | 54.6 + 9.5 MiB |
| the same with its patch (144 MB) and DLC 1 (311 MB) `.vpk` | campaign event card, 76 s | base 53.9 + 9.5, patch 132.8 + 1.8, DLC 1.1 + 2.9 MiB |
| Omega base (23.9 GB) and patch (3.4 GB) `.pkg` | the 2048 campaign grid, 91 s | base 31.1 + 2.0, patch 20.4 + 25.0 MiB |
| Omega base alone (2026-11-30) | main menu, campaign grid, then a Time Trial on Anulpha Pass Reverse through RACEBOX, no fault | not measured |

The test `.vpk` patch is deflated, and these runs predate the seek index: its
large entries were then inflated whole into the module's memory, 135 MiB of a
144 MB file.
A real console dump has not been tried, here or on the desktop.

**A race load that traps** (headless Chromium, 2026-11-30): the 2048 campaign's first event
(`Data\Environments2048\tower\track.vex`) ends in a wasm `unreachable` trap on the race
load's worker, from the base alone and from the base and patch alike, and from a web build of
`5f1b13044`, before base-only support. The same circuit loads on desktop. The cause was not read.

To repeat a run:

```sh
just web
uv run --with playwright python3 scripts/web-screenshot.py \
    --image data/images/omega-ps4-eu.pkg --also data/images/omega-ps4-eu-patch.pkg \
    --out data/web-shots --at 30,60,90 --press Enter@32 --press Enter@45 \
    --press Enter@62 --expect-clean
```

## Browser support

WebGPU is required; there is no WebGL fallback (`adapter::BACKENDS` is
`PRIMARY`, which includes the browser's WebGPU and excludes GL, for the reason
that constant's own documentation gives). The picker page lists every disc it knows, with the formats it accepts and how
far each gets; that table is checked against `docs/overview/status.md`,
section 9, by `crates/bytes/tests/web_picker_table.rs`. WebGPU ships in Chrome and Edge 113+
(Windows, macOS, ChromeOS; Android 121+), Safari 26, and Firefox 141+ on Windows.
Chromium on Linux still needs `--enable-unsafe-webgpu --enable-features=Vulkan`:
without the Vulkan feature it may hand out a software adapter (SwiftShader), which
the page names in a notice ("Troubleshooting", "A software (CPU) adapter").
Firefox on Linux needs `dom.webgpu.enabled` and `gfx.webgpu.ignore-blocklist`
set in `about:config` (Firefox 155 then hands out a hardware adapter, headless
included). The page says so, at load and before any disc is picked, when
`navigator.gpu` is missing or when the page is not cross-origin isolated
(above), which every one of these browsers supports; "Troubleshooting" lists
every message.

## Verifying it

`just check-web` (part of `just` and `just gate-affected`) stages the page's
files with empty stand-ins for the build's and runs `scripts/check-web-page.py`
over them ("Hosting"), and type-checks the
module with `scripts/build-web.sh --check`: the same nightly, `-Z build-std`,
target features and link flags as `just web`, for both the `web` and the
`web,fault-test` features, in `target/web-threads`. About 50 s cold and 10 s
warm; it needs that nightly with `rust-src` and the wasm32 target, and fails
with the install command when they are missing. It is a type check only (no
`wasm-bindgen`, no `wasm-opt`), and it denies no warnings: the module still
builds with 22.

`scripts/web-screenshot.py` serves a built `dist` folder, opens it in headless
Chromium with WebGPU on, hands an image to the file input, and writes
screenshots at given times; it presses, holds and releases keys, clicks, and
counts animation frames. The browser is muted. It serves `--dist` through
`scripts/serve-web.py`, COOP/COEP included; `--url` drives a page another
server already serves instead (`npx wrangler pages dev`), `--read memory`
forces the in-memory fallback, and the script prints `crossOriginIsolated`.
`--browser firefox` runs Playwright's Firefox with the two WebGPU prefs above;
`--key FILE --key-mode pick|drop|hex|drop-image` hands an encrypted image's key
to the page the way the mode says ("Disc keys"); `--stalls MS` lists every gap between animation frames longer than `MS` once
the run ends, timed from the pick, which is the responsiveness number (a
screenshot waits for a free page thread, so its timestamp hides a stall);
`--dpr N` is the browser's real device scale factor; `--grant PERMISSION[@T]`
grants a permission, from the start or at `T` (`clipboard-read` after a COPY
press reads back what the page wrote with no permission of its own);
`--swipe X0,Y0,X1,Y1,MS@T` drags one finger over `MS` ms and lifts it, and
`--tap X,Y@T` taps, both as real touches through Chrome DevTools
(`Input.dispatchTouchEvent`), which winit reports as `WindowEvent::Touch`;
`--profile FROM-TO` (Chromium, repeatable) records a CPU profile of the page's thread between those seconds after the pick, prints the 25 heaviest functions by self time and writes `<out>/profile-FROM.cpuprofile` (a module with function names wants `OAG_WEB_NO_OPT=1 just web`, which skips `wasm-opt`; the sampling perturbs frame times, so a stall table comes from a run without it);
`--reload SECONDS` reloads the page then; `--audio-wav FILE` records
`--audio-seconds` of what the audio worklet outputs ("Sound"). Chromium runs
with `--mute-audio --disable-audio-output`: the second renders to a fake sink,
which still drives the worklet, so no stream reaches the host's sound server at
all (checked with `pactl list sink-inputs` during a run). Firefox has no such
sink, so `--browser firefox` loads the page with `?audio=off` and refuses
`--audio-wav`. The walk this page's
claims rest on, from Language Selection to a race on Moa Therma White:

```sh
just web
uv run --with playwright python3 scripts/web-screenshot.py \
    --image data/images/pulse-psp-eu.chd --out data/web-shots \
    --at 80,86,95,110 --press Enter@8 --press Enter@11 --press Space@14 \
    --press Enter@18 --press Enter@22 --press Enter@26 --press Enter@30 \
    --press Enter@74 --press Enter@78 --press Enter@82 --down x@88 --fps 5
```

The first Enter skips the intro movie, which plays since 2026-10-09
("Movies"). Since the name prompt (ENTER YOUR NAME) the walk reaches Ship
Select at 72 s and needs the three later presses to race (2026-11-10, a race at
60.2 fps in Chromium 154).

The encrypted HD image takes its key from the same command with
`--key data/images/hdfury-ps3-eu.dkey --key-mode drop` (or `pick`, `hex`,
`key-first`); `--key-mode drop-image` drops the image alone.

And Wipeout HD into the campaign's first event (Blitzed, Talon's Junction,
Venom, Assegai), the load "Threads" measures:

```sh
uv run --with playwright python3 scripts/web-screenshot.py \
    --image data/images/hdfury-ps3-eu-dec.iso --out data/web-shots \
    --at 50.3,50.8,51.3,51.8,52.3,53,60 --press Enter@15 --press Enter@25 \
    --press Enter@35 --press Enter@45 --press Enter@50 --log debug --stalls 100
```

Firefox draws slower, so its walks want the presses further apart.

### The shader smoke test

`scripts/check-web-shaders.py` (`just check-web-shaders`; run by CI's `web-shaders` job, not
by the local `just` gate, whose runtime is long enough already) creates every WGSL module the web build emits with
`device.createShaderModule` in a real browser and fails on any
`getCompilationInfo()` message of type `error`, printing the module, the line,
the function it is in and Tint's own notes (which call chain made the value
non-uniform). The modules are the build scripts' `$OUT_DIR/*.wgsl` of
`oag-mesh`, `oag-fx`, `oag-post`, `oag-render`, `oag-present` and `oag-game`,
located through `cargo check --message-format=json` (no stale build directory
is read), plus the five built-in screen filters, which `oag-post` joins at run
time (`crates/post/examples/screen_filters_wgsl.rs`): 44 modules. The wasm
build's `mesh.wgsl` is byte-identical to the native one (`cmp`, 2026-10-15), so
this is the text the page is handed. `oag-view`'s shader is not in the web
build and is left out. **No disc image or game file is read**, so CI, which has
none, runs it: every `ShaderSource::Wgsl` site in the workspace is an
`include_str!` of one of those artifacts or `Preset::wgsl()` over the five
files in `assets/shaders/screen/` (checked by `rg`, 2026-10-15), and no module
is keyed off disc data. A player's own screen-filter file under their config
directory is the one module the check cannot see. Pipeline `override`
constants are not module text and are not varied.

- **Chromium and Chrome** run on `--enable-unsafe-webgpu
  --use-webgpu-adapter=swiftshader`: Chromium's own CPU adapter, so no GPU is
  needed and the answer is the WGSL compiler's alone, which is the same on
  every GPU. Headless Chromium 154.0.8037.97 gave a `google swiftshader`
  adapter and reproduced the `zone_glow` error on the unfixed shader.
  `--chromium PATH` names another binary (Chrome beta), `$OAG_CHROMIUM` too.
- **Firefox** (`--browser firefox`, Playwright's own build with the two WebGPU
  prefs; `--firefox-binary` names an installed one) accepted all 44 modules
  including the one Chromium 154 rejected, so the two compilers do differ. It
  gives an adapter only on a GPU: under lavapipe
  (`VK_ICD_FILENAMES=.../lvp_icd.json`, with and without the sandboxes off,
  `forceFallbackAdapter`, `gfx.webgpu.force-fallback`) `requestAdapter()`
  returned null in Firefox 153 (Playwright's build 1538) on this machine; with a GPU it gave an adapter whose `info` is empty. So Firefox is a local check and
  is not in CI; the script says "no WebGPU adapter, nothing was checked" rather
  than passing.
- **The walk with the fix** (Chromium 154, dev build, the Pulse PSP walk in
  this section, 2026-10-15): the race draws, with sky, track, scenery, craft,
  HUD and the "wrong way" banner, at 60.2 fps. On this notebook that needed
  the Intel iGPU (`VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/intel_icd.json`):
  on the default adapter, the NVIDIA card, every still from the front end on
  was a blank white page (a screenshot of an undrawn canvas, 3,226 bytes each),
  with no error in the page's log. Not investigated; it is not a shader error.
- **Safari's compiler (WebKit's)** is not covered: no WebKit here has been
  shown to give a WebGPU adapter headless on Linux, and a macOS runner is not
  set up. Open.
- **A skip is loud.** With no Chromium or Chrome (or no `uv`/`playwright`) the
  script prints `SKIPPED, nothing was checked` and why, and exits 0 on a
  developer machine; `OAG_REQUIRE_WEB_SHADERS=1`, which CI sets, makes it exit
  1.
- **What it does not find.** A module is created alone, so a pipeline layout
  that disagrees with the shader's bindings, an `override` given a bad value or
  a limit the device lacks still shows only in a race. Tint also stops at the
  first uniformity error in a module, so a red run may hide a second one.
- **CI** (`web-shaders` in `.github/workflows/ci.yml`) runs the same script on
  Chrome stable and Chrome beta (`browser-actions/setup-chrome`), the second to
  catch the next Tint tightening before a player does. It could not be run from
  here, so the runner is unverified (HANDOVER.md lists what).
- **CI** (`web-compile` in `.github/workflows/ci.yml`) runs `cargo check` of the
  `oag_web` example for wasm32 with the pinned nightly on every push and pull
  request (about 1.5 minutes cold on a loaded machine; no `-Z build-std`, no
  link, so it does not need `rust-src`). Cargo builds an example's
  dev-dependencies, so a dependency that is fine for tests but not for wasm32
  fails there: `oag-game`'s `oag-schema` with `validate` (`toml-schema` calls
  `url::Url::from_file_path`, absent on wasm32) broke the nightly's Pages job
  four nights running while every other check was green. The dev-dependency is
  now `cfg(not(target_arch = "wasm32"))`. Locally:
  `cargo +nightly-2026-10-08 check --target wasm32-unknown-unknown -p oag-game
  --no-default-features --example oag_web --features web` (and again with
  `--features web,fault-test`, which the same job runs, so the fault hook of
  "Reproducing every message" keeps compiling).

`/usr/bin/chromium` (Chromium 153 for the walks above; 154 since 2026-10-12) is the browser it was run with: Playwright's
own Chromium build has no WebGPU on Linux. Headless Chromium here reports a hardware
adapter (`GPUAdapterInfo`: vendor `amd`, architecture `rdna-3`,
`isFallbackAdapter` false), not SwiftShader; `fps: 60.2` is the
`requestAnimationFrame` rate during the race, which is the cap, not a measure of
headroom. Native and web frames of the Language Selection screen match glyph for
glyph, each with the menu's backdrop movie behind it ("Movies").

The simulation's determinism on wasm is checked by `just test-wasm`: the
`oag-core` determinism test against its committed reference, and the
`oag-physics`, `oag-gameplay`, `oag-race` and `oag-ai` suites, built for
`wasm32-wasip1` (the browser target's code generation, with a runner) and run
under wasmtime. All pass, debug and release (2026-10-09, wasmtime 49). The same
suites pass built the way the web module is, with the pinned nightly,
`-Z build-std=std,panic_abort -Z panic-abort-tests` and
`+atomics,+bulk-memory,+mutable-globals` (2026-10-09, run with
`CARGO_TARGET_WASM32_WASIP1_RUNNER="wasmtime -W threads=y"`). That run
covers the atomics code generation, which is what could touch a float; its
memory was not shared (no `--shared-memory` link argument), which no
simulation code can observe on one thread.

## Troubleshooting

**The page shows a message** ("OpenAntiGrav stopped", "This browser has no WebGPU",
and the rest): "What the page says when something fails", below, lists each one.

**Profiling the page, or a report with readable frames: add `?profile=1`** (or
`?debug=1`) to the address. The page then loads `oag_web_bg.named.wasm`, the
same build as `oag_web_bg.wasm` but with its function names kept (`wasm-opt -O -g`
in `scripts/build-web.sh`; 19.4 MB against 18.0 MB, 2026-11-11), and hands that
module to every worker, so a profiler's wasm frames and a report's stack read as
Rust paths instead of `wasm-function[N]`. In Firefox: `about:profiling`, preset
"Graphics" with "JavaScript" on, Start Recording, open the page with
`?profile=1`, pick the image, reproduce, Capture (Ctrl+Shift+2), then save or
upload the profile. Measured on a Pulse boot in Firefox 159: without the
parameter 0 of 574 wasm frame names carry a Rust path; with it 260 of 572 do, on
the page's thread and on the workers (the audio render loop, the menu music).
The hosted page loads it too: all three modules are served from the R2 bucket
(`assets.oag.topaxi.com`, "Hosting"), where Pages' 25 MiB cap does not apply
(the named module measured 26.23 MB on 2026-12-12, the stripped one 24.3 MB). A
host whose folder has no named module (a build that stripped it) answers the
page's `HEAD` probe with an error, and the page logs that it fell back to
`oag_web_bg.wasm`.

**Firefox: the page froze right after the `renderer:` line**, "a page is slowing
down Firefox", while a Private Window boots: a saved screen filter
(`[render_profiles."Wipeout Pulse (PSP)"] screen_filter = "psp-3000"`) made the
first frame wait on a wgpu error scope on the page's thread. Fixed on
2026-11-11; "The page's thread may not wait" below has the cause, and every
wait of that kind now ends in the page's report instead of a frozen tab. On an
older deploy, setting SCREEN FILTER to off (or clearing the site's storage)
boots again.

**A bug that a deploy fixed is still there: hard-reload (Ctrl+Shift+R)**, or a
browser may still run the previous deploy's module. Until the layout of
2026-11-30 ("Hosting" below) the custom domain let a browser keep `main.js` for
four hours; a live SCREEN FILTER change that froze Firefox after the fix above
was this.
`check-web-faults.py`'s `live-settings` case changes RENDER SCALE,
RECONSTRUCTION, MSAA, MOTION BLUR, SHADOWS and SCREEN FILTER from the menus
while the page runs, and requires each to reach the saved settings with no
report.

**Chromium on Linux: sound plays and the canvas stays white** (a
report of 2026-11-30, Chromium 158; the machine, an AMD RX 7800 XT under niri,
is inferred from the edit that followed on it, not confirmed). The report ended
after `Vulkan` was added to the `--enable-features` line of that machine's
`~/.config/chromium-flags.conf`, which also has `--use-angle=vulkan`:

```
--enable-features=VaapiVideoDecodeLinuxGL,Vulkan
--use-angle=vulkan
```

With the file above and no
other switch, headed Chromium 158 on a private compositor (niri nested in a
headless sway) got a hardware adapter and drew the published page, without
`--enable-unsafe-webgpu`. Which adapter the white tab had was not recorded then
("A software (CPU) adapter", below, has a later console from it), and
the white canvas was **not reproduced** here with the earlier file: the same
published build drew its intro and Language Selection headless on the AMD
adapter, and headed on nested niri and on sway with
`--enable-unsafe-webgpu --enable-features=Vulkan`, although Chromium logs
`'--ozone-platform=wayland' is not compatible with Vulkan` there; with the
earlier file and no switch it showed the `no-adapter` report. The one white
canvas found is headless Chromium on a SwiftShader adapter without Vulkan, where
a page that only clears a canvas red is white as well.

A page could also tell that case from a working one by reading the canvas back:
drawn into a 2D canvas with `drawImage` it read `0,0,0,0` in the two headless
white modes (`--use-webgpu-adapter=swiftshader`, and `--enable-unsafe-webgpu`
alone) and the clear colour on the AMD adapter, on SwiftShader with Vulkan and in
headed Firefox 159 (2026-11-30). Nothing uses it: it was never run against a
white headed window. What the page does instead is name the software adapter and
report a lost device (below).

**A software (CPU) adapter, and the white page that follows** (a user's
console, 2026-11-30): Chromium on Linux without the Vulkan
feature logged `web: adapter "" (Cpu)`, then
`web: the WebGPU device was lost (Destroyed): Device was destroyed.` after the
first window resize, then showed a white page while frames kept running; with the
feature it draws. Headless
Chromium 158 on the bare SwiftShader mode reproduces it exactly
(`scripts/web-screenshot.py --software bare --log debug`, the loss follows the
boot's first resize), and so does `--enable-unsafe-webgpu` with no other switch
(`--plain --flag=--enable-unsafe-webgpu`: the same adapter, notice and loss).
A page reload and the menu's quit on a hardware adapter raise no report.
**The game did not destroy the device**: no web path calls
`Device::destroy` (the pinned wgpu's web `Device` does nothing on drop), and a
wrapper on `GPUDevice.prototype.destroy`, which fired for a control call, stayed
silent through that run. Chromium ends it itself; why is not known. The page now
does two things, both in `web/fault.js`'s report:

- a software adapter (`isFallbackAdapter`, which wgpu reports as
  `DeviceType::Cpu`) raises the dismissable `software-adapter` notice at start,
  naming what to do. The game is not refused: on SwiftShader with Vulkan it draws
  and plays, slowly (frames of 40 to 120 ms);
- a lost device is a fatal `gpu-lost` report **whatever reason it carries**, and a
  `warn` line with the reason. `Destroyed` used to be taken as the game's own
  teardown and dropped, which left the white page with nothing said.

**The log says `renderer: webgpu:  (cpu)`** (and the page showed the
`software-adapter` notice). The browser gave WebGPU a software
adapter (the `web: adapter "" (Cpu)` line says the same); frames then take 40 to
90 ms. On Linux Chrome and Chromium this is what you get without the Vulkan
feature. Start the browser with

```sh
google-chrome --enable-unsafe-webgpu --enable-features=Vulkan
```

or switch "Vulkan" and "Unsafe WebGPU Support" on in `chrome://flags`, restart,
and open `chrome://gpu`: its "WebGPU" line should read "Hardware accelerated"
and the adapter list should name your GPU rather than SwiftShader. A hardware
adapter logs `renderer: webgpu:  (setting: default, ...)` with no `(cpu)`.

**A `createBuffer ... mappedAtCreation == true` RangeError on a software
adapter** (2026-10-09: reproduced at the first window resize on
`--use-webgpu-adapter=swiftshader` with no Vulkan feature, 32-byte buffer) was
the small constant buffers built mapped. They are filled through
`oag_gpu::init_buffer` now, which writes through the queue on the web and maps
only on native, so a software adapter no longer panics there. That bare
SwiftShader mode still never presents the canvas (it stays white, and the browser
ends the device at the first resize, above), which is a reason to use the flags
above, not something the game can repair. `scripts/web-screenshot.py --software`
runs the presenting CPU adapter and `--software bare` that mode; on either the
`software-adapter` notice covers the page and keeps the keys from the game, so a
scripted walk dismisses it first (`--eval "oagDismissFault()@N"`); `--resize WxH@SECONDS` resizes the
viewport mid-run.

**Firefox on Linux: the game runs (the console logs `renderer: webgpu:` and
frame lines) but the canvas stays black** (2026-11-11, Firefox 159 on a niri
Wayland session, hybrid Intel Arc 130T/140T plus NVIDIA RTX PRO 2000 laptop, a
fresh profile with `dom.webgpu.enabled` and `gfx.webgpu.ignore-blocklist` on).
Firefox's own WebGPU sample (`webgpu.github.io/webgpu-samples`, rotatingCube)
is black in the same profile too, and Firefox writes
`[GFX1-]: dmabuf image neither requires nor prefers a dedicated allocation` to
its standard error: 92 to 531 times in a 4 to 5 s run of the sample or of a
page that only clears its canvas, but only 4 times in a 28 s run of the game,
which is black all the same. That is Firefox's
present path without a readback (a DMABuf shared with the compositor), not the
game: with `dom.webgpu.allow-present-without-readback` set to `false` in
`about:config` both draw, the game through its boot movie to the menus. The
picker page's note names that pref. Both GPUs were tried through
`VK_DRIVER_FILES` (the Intel or the NVIDIA ICD); the adapter reports no name,
so which one served is inferred from the ICD changing the outcome (the cube
sample lost its device on the NVIDIA ICD and not on the Intel one, black on
both). The game sees no error and no lost device on that path, so the page
cannot tell the player. Headless Firefox, Firefox under Xvfb and Firefox on a
headless sway take the readback path and draw.

A canvas configured `rgba8unorm` instead of Firefox's preferred `bgra8unorm`
draws on that Wayland session with the pref at its default, but **crashes**
Firefox 159 headless and under Xvfb (software WebRender), a 40-line page that
only clears the canvas included; so the game keeps the preferred format.

### What the page says when something fails

Every way the web build can fail ends in one in-page message, never a frozen
or white canvas and never a cascade of console errors. `web/fault.js` owns it:
a dialog (`role="alertdialog"`, `#oag-fault`, its kind in `data-kind`) that
names what happened in a sentence, says what the player can do, and has
**Copy details** (clipboard, with a selectable text box under "Technical
details" for a browser that refuses the clipboard) and either **Reload the
page** (the game has stopped) or a button that dismisses it (the game runs
on). The details text is the build hash (`pkg/<hash>/`), the page's address
without its query, the browser, whether the page is cross-origin isolated,
the adapter, the module's memory against its 4 GiB ceiling, the picked
image's **file name** and the error with its stack; no path, no disc key, no
storage. The console gets one `oag:` error line with the same text.

A fatal report replaces a dialog that lets the game go on (a validation notice,
then a lost device); anything else after the first report is hidden. A disc
failure found before the game starts (the picker's check of the image) offers
"Back to the picker"; one found after `start` has run the module's GPU set-up
offers "Choose another image", which reloads the page, because a second `start`
in one page is not supported ("Quitting").

What makes it one report:

- **A guard on the module** (above): once the module has trapped, panicked or
  reported a fatal GPU error, nothing enters it, its workers are ended and the
  sound stops, so no second trap can follow. Later page errors are hidden (the
  `error` and `unhandledrejection` handlers cancel them) and counted in the
  details.
- **One path in.** Rust reaches the page through `oagFatal(kind, detail)` and
  `oagNotice(kind, detail)` (`gpu::web::fatal`, `notice`; the panic hook), a
  worker through a message `main.js` forwards. `oag_game::web_fault::Kind` is
  the module's side of the vocabulary, with the classification (a wgpu error's
  variant, a lost device's reason, an `oag-disc` or `oag-assets` error to
  unreadable or unsupported) under unit tests, and a test fails when
  `web/fault.js` lacks a row for a kind the module can send or has a row
  nothing can send.

| Message (title) | Kind | What happened | What to do |
| --- | --- | --- | --- |
| OpenAntiGrav stopped | `panic` | a Rust panic, on the page's thread or a worker | reload; report with the details |
| OpenAntiGrav stopped | `trap` | a WebAssembly trap (`unreachable`, memory out of bounds, the engine's own stack limit) | reload; report |
| OpenAntiGrav ran out of memory | `out-of-memory` | a trap with the module at 90 % of its 4 GiB, or an allocation failure in the stack | close tabs and programs, reload; a PSP disc needs less than HD |
| The graphics card ran out of memory | `gpu-out-of-memory` | WebGPU's out-of-memory error | close what uses the card, reload |
| The browser's graphics layer failed | `gpu-internal` | WebGPU's internal error | reload; update browser and driver |
| The graphics card connection was lost | `gpu-lost` | the device was lost, for either reason WebGPU gives | reload; update driver |
| The browser is drawing without your graphics card | `software-adapter` | the adapter is a software (CPU) one; **the game keeps running**, and may draw nothing | Chrome on Linux: the flags; else hardware acceleration on; "Keep playing" if it draws |
| The graphics card rejected a drawing command | `gpu-validation` | a validation error; **the game keeps running**, the dialog is shown once and dismisses | reload if the picture is wrong |
| This browser has no WebGPU | `no-webgpu` | no `navigator.gpu` | the browser's own advice (below) |
| The browser gave the game no graphics card | `no-adapter` | `requestAdapter()` resolved null | the browser's own advice; hardware acceleration on |
| The graphics card refused the game | `device-request` | `requestDevice` failed | update browser and driver |
| This page is missing its security headers | `no-isolation` | no COOP/COEP, so no shared memory | use the hosted page or `scripts/serve-web.py`; leave an in-app browser |
| The game could not be downloaded | `module-load` | the glue or the wasm did not fetch | check the connection, reload |
| This browser cannot run the game | `wasm-unsupported` | a `CompileError` or `LinkError` | update the browser |
| The browser would not give the game memory | `wasm-memory` | the shared memory could not be allocated at start | close tabs; use a computer |
| That file is not a disc image the game can play | `disc-unsupported` | a file that read and holds no game (not a disc, an empty ISO, another title) | pick a supported image |
| That Vita .pkg is still encrypted | `vita-pkg-encrypted` | a Vita `.pkg` as the store ships it | pick a `.vpk` (the dialog links how) |
| That package needs its partner | `package-pair` | a PS4 patch `.pkg` alone | pick the base too |
| The disc image could not be read | `disc-unreadable` | cut short or damaged, or the browser lost access mid-run (on a read in the game the page stops, so the dialog reloads) | check the file, pick it again |
| The game could not start | `startup` | anything else before the first frame | reload; report |

The advice for `no-webgpu` and `no-adapter` is the browser's own: Firefox on
Linux, the two `about:config` prefs ("Browser support"); Chrome and Chromium on
Linux, the flags in "The log says `renderer: webgpu:  (cpu)`" above; Safari,
26 or newer. A fatal report while the adapter is a software one adds those flags.

**The page stopped by itself with a blank canvas** is the class this replaces:
if it still happens, no report was raised, which is a bug in `web/fault.js`'s
coverage; open the console, whose `oag:` line would be absent.

### Reproducing every message

`OAG_WEB_FAULT_TEST=1 just web --dev` builds a module with the cargo feature
`fault-test`, which adds `fault_test(what)` (`window.oagFaultTest`): `panic`,
`trap` (an `unreachable`), `stack` (the page's own stack, 64 KiB frames, the
boot's real failure: `memory access out of bounds`), `recursion` (the engine's
stack), `memory` (the 4 GiB reserved, then one allocation more), `worker-panic`,
`worker-trap`, `worker-stack`, `gpu-validation` (an invalid buffer on the live
device: real), `gpu-out-of-memory`, `gpu-internal` and `gpu-lost` (the error
handed to the callback the browser's would reach: synthetic). A build without the
variable has no such export, and `pages.yml` does not set it.

```sh
OAG_WEB_FAULT_TEST=1 just web --dev
uv run --with playwright python3 scripts/check-web-faults.py \
    --pulse data/images/pulse-psp-eu.chd --out data/web-faults --browser both
```

`scripts/check-web-faults.py` drives `web-screenshot.py --expect-fault KIND` for
each case: the run must end with exactly one report of that kind, one `oag:`
console error and no uncaught page error, and it leaves `fault.png` and
`fault-details.txt` under `<out>/<browser>-<case>/`. The browser-only classes are
real where it can: Chromium started with no WebGPU switches (`--plain`) has
`navigator.gpu` and no adapter, Firefox without its prefs has no `navigator.gpu`,
`--no-isolation` serves without COOP/COEP (`serve-web.py --no-isolation`),
`--block` fails the glue or the wasm, `--truncate` hands a cut-short image,
`--lose-image` deletes the picked file under the page (a real failed read, on the worker's `FileReaderSync` or the page's request), and `--crash-gpu` crashes Chromium's GPU
process (`Browser.crashGpuProcess`, a real lost device), `gpu-destroyed` calls
`destroy()` on the page's own device from outside the module (the `destroyed`
reason), and `software-adapter` and `software-bare` run Chromium on SwiftShader
with and without Vulkan (the notice, then for the bare mode the loss that replaces
it). A wasm out-of-memory at
start and a compile error are synthetic (`--init-script`). It is not in `just`:
it wants browsers and a disc image.

## Hosting

Cloudflare Pages, project `oag-play` (`oag-play.pages.dev`), at
https://play.oag.topaxi.com/, is the only host of the play build;
`.github/workflows/pages.yml` ("Pages (Cloudflare)") builds the folder and
deploys it. The project `openantigrav` (`openantigrav.pages.dev`) is the official
website's, from its own repository, and serves the TOML schemas
(`https://openantigrav.pages.dev/mods/schemas/v1/<kind>.tosd`, `oag_schema::BASE`).
Browser storage is per origin, so a profile kept at an old host does not follow
to a new one. GitHub Pages was dropped on 2026-10-09 (a
decision): it cannot send response headers, and the threaded module needs two.

Cloudflare reads `_headers` from the deployed folder: `Cross-Origin-Opener-Policy:
same-origin` and `Cross-Origin-Embedder-Policy: require-corp` on every path, which
make `crossOriginIsolated` true (what `SharedArrayBuffer` and so the module's
shared memory need), and `Cache-Control: public, max-age=31536000, immutable`
on `pkg/*`, whose directory name is the content hash. `index.html` is the only
page file with a fixed name, and both addresses serve it `max-age=0`. The page
loads nothing from another origin, so `require-corp` blocks nothing it uses;
`worker.js` and the module are same-origin. No `coi-serviceworker` and no
second, single-threaded module.

**A per-file `no-cache` does not hold on the custom domain.** `curl -sI` on
2026-11-30, with `_headers` giving `main.js` `Cache-Control: no-cache`:

| File | `openantigrav.pages.dev` | `oag.topaxi.com` |
| --- | --- | --- |
| `main.js`, `movie.js` | `no-cache` | `max-age=14400` |
| `avcodec.js` (no rule of its own) | `public, max-age=0, must-revalidate` | `public, max-age=14400, must-revalidate` |
| `/` | `public, max-age=0, must-revalidate` | the same |
| `pkg/<hash>/oag_web.js` | `public, max-age=31536000, immutable` | the same |

So the zone's browser TTL (4 hours) replaces what the origin sends, and a
returning browser could run the previous deploy's `main.js`, with its `pkg/`
directory, under the new `index.html`. That is why every page file now lives in
`pkg/<hash>/`. A tab left open across a deploy still asks for files of the
deploy it loaded (`worker.js`, `oag_av.wasm` on first use). After a publish,
this prints `max-age=31536000, immutable` for the script `index.html` names:

```sh
page=$(curl -s https://play.oag.topaxi.com/)
script=$(echo "$page" | grep -o 'pkg/[0-9a-f]*/main.js')
curl -sI "https://play.oag.topaxi.com/$script" | grep -i '^cache-control'
```

**The `.wasm` modules are not on Pages.** Pages refuses a file over 25 MiB, and
the game's module (24.3 MB stripped, 26.23 MB named, 2026-12-12) is too close to
the cap to count on. `oag_web_bg.wasm`, `oag_web_bg.named.wasm` and `oag_av.wasm`
live in the R2 bucket `oag-play-assets`, which has the custom domain
`https://assets.oag.topaxi.com/` (zone `topaxi.com`), under the same key they
have in the folder: `pkg/<hash>/<name>.wasm`. The hash is the content hash, so
an upload never changes an object a live page uses, a page of an older deploy
keeps finding its own modules, and nothing is ever overwritten with different
bytes. `scripts/build-web.sh` with `OAG_WEB_ASSET_ORIGIN=https://assets.oag.topaxi.com`
(pages.yml sets it) writes that origin into `main.js` and `avcodec.js`
(`ASSET_ORIGIN`); unset, as in `just web`, they load from beside the script. The
glue, the worker script, the mods and the page stay on Pages: the glue and
`worker.js` must be same-origin to start a worker, and the module reaches every
worker as a compiled object, not a URL. What the bucket must send:

- `Content-Type: application/wasm` (set on each object; a browser compiles while
  it streams only for that type);
- `Access-Control-Allow-Origin` for the page's origin (the bucket's CORS rule:
  `https://play.oag.topaxi.com`, `https://oag-play.pages.dev`, and
  `localhost`/`127.0.0.1` ports 8000 and 8798 for a local build; GET and HEAD).
  The page is `require-corp`, and a CORS-mode fetch is what lets it use a
  cross-origin module; `oag_av.wasm` is read with a synchronous XHR, which the
  same rule covers;
- `Cache-Control: public, max-age=31536000, immutable` (set on each object).

`scripts/upload-web-modules.sh <dist> <bucket> <origin>` does the upload
(`wrangler r2 object put --remote`), fetches every object back from the origin
with an `Origin` header and checks status, type, CORS, cache and length, deletes
the modules from the folder and fails on any file left over 25 MiB. A refused
upload prints wrangler's message and names the permission: **the token in
`CLOUDFLARE_API_TOKEN` needs "Workers R2 Storage: Edit"** (account scope) beside
the Pages one. The job uploads before it deploys Pages, so a page never goes
live without its modules. Bucket setup, once (`wrangler`, account of the
`oag-play` project): `r2 bucket create oag-play-assets`, `r2 bucket domain add
oag-play-assets --domain assets.oag.topaxi.com --zone-id <topaxi.com>`, `r2
bucket cors set` with the origins above. A new host for the page needs its origin
added to the CORS rule. Check an object:

```sh
curl -sI -H 'Origin: https://play.oag.topaxi.com' \
  https://assets.oag.topaxi.com/pkg/<hash>/oag_web_bg.wasm
```

The workflow: `build` checks out with the submodules (the official mods) and
runs `scripts/build-web.sh` on `ubuntu-latest` with the
pinned nightly (`nightly-2026-10-08`, `rust-src`, the wasm32 target),
`wasm-bindgen` at the `Cargo.lock` version and binaryen 130 from their release
tarballs, then uploads `target/web/dist` as the `web-dist` artifact;
`deploy-cloudflare` downloads it, uploads the modules (above) and runs `cloudflare/wrangler-action@v4` with
`pages deploy dist --project-name oag-play --branch main`, the token from
the repository secret `CLOUDFLARE_API_TOKEN` and the account from the
repository variable `CLOUDFLARE_ACCOUNT_ID`. That job is skipped when the
variable is unset (a fork). It runs on a `v*` tag or by hand.

`nightly.yml` calls this workflow as its `web` job (`workflow_call`, `secrets:
inherit`) after its own `check`, only on a night that builds a new commit; a
manual dispatch of either stays. `actionlint` passes on both; `act -n` plans
the nightly's first job and cannot go further here (podman, below).

The deploy has not run on GitHub yet. `act` cannot run the workflow on a podman
host (`docker cp` into the image's `/var/run/act` fails with "path escapes from
parent", with or without `--use-new-action-cache`), so the single-threaded
build job's steps were run in a clean `rust:1.99-bookworm` container from an
export of the committed tree instead (2 min 30 s from a cold cache); the
threaded build has been run locally only, and the nightly install step is
untried in CI. The Cloudflare side was checked locally against `npx wrangler
pages dev target/web/dist --port 8798` (wrangler 4.149), which applies
`_headers` the way Pages does: `curl -I` shows both COOP/COEP headers on `/`
and on `worker.js`, `crossOriginIsolated` reads true in the page, and an HD and
a Pulse race run there (2026-10-09). `actionlint` passes on the workflow.

## Threads

### Exit and GPU workers

Natively, `oag_thread::gpu_workers` is the one place the process waits for threads that hold the
`wgpu` device (the race load's texture sink, EndRace prefetch, race build, the menus' opened source,
a parked race's drop) before `main` returns. The web build has nothing to wait for: the race build
runs inline, the EndRace prefetch type is uninhabited, the race load has no sink there, and closing
the page ends every Web Worker with it.

**What it prevents, measured on NVIDIA 615.78.08, Linux, 2026-11-06.** The load opens a texture sink,
so `race-load` is inside the driver for every texture and its result holds their views, and it was
not registered. A run ending during a load then crashed: 3 of 8 runs of
`campaign_cursor_ground_truth::the_2048_map_reopens_on_the_event_last_started` alone on an idle GPU,
none of 7 on Intel's driver. All 15 `oag-game` cores `coredumpctl` still held have the same shape: a
`SIGSEGV` on `race-load` in a `--drive` script ending at `stage=loading`. In the symbolised one the
main thread is in libc `exit()`, running `libEGL_nvidia`'s exit handler down into
`libnvidia-eglcore`, and `race-load` is in `texture_sink::offer` -> `wgpu_hal`'s
`create_image_without_memory_with_tiling` -> `vkCreateImage`, which jumped from `libnvidia-eglcore`
to a heap address (`SEGV_ACCERR`, mapped but not executable). That is consistent with an indirect
call through driver state the exit handler had freed; the driver is closed, so it is not proved.
Calling Vulkan while the process exits is our bug, not the driver's.

**The `egl` in those names is NVIDIA's Vulkan driver, not a GL path of ours.** `nvidia_icd.json`
names `libGLX_nvidia.so.0`, which loads `libEGL.so.1`, which loads `libEGL_nvidia.so.0`, which loads
`libnvidia-eglcore` (`LD_DEBUG=files`). `oag_game::adapter::BACKENDS` never asks for wgpu's GL
backend.

**A player reaches this too, measured.** `--drive` runs the real session
(`crates/game/src/app/drive.rs`), and closing the window on the loading screen takes the same route:
`event_loop.exit()`, `Session::drop`, `main` returning. A real X11 window on Xvfb on the NVIDIA GPU,
sent `WM_DELETE_WINDOW` once `race load reached` is logged (2048, first event), with `race-load` left
out of the registry: 3 of 9 closes crashed (`SIGSEGV` on `race-load`, exit -11). With it registered:
0 of 9, every run logged the wait and exited 0. In about one run in eight the close never took
effect within 30 s, on both binaries; that is not this crash, and the harness is not the cause
(see "A close that does not land", below).

**The fix, in numbers.** The same test on the same machine with the registration removed: 6 of 8 runs
crashed, 12 s when one passed. With it: 30 of 30 passed, no new core, about 16.5 s. Before the stop
checks below, a close waited out the rest of the load: 0.5 s (Pulse), 3.7 s (2048), 3.9 s (HD) from
a launch's first frame in a debug build.

**The load and the scene build stop at their next checkpoint** (`oag_raceplay::stages::checkpoint`
and `reach`, `oag_raceplay::stages::reader`, `mesh_render::build`, `rcs::build_with_options`,
`Scene::new`, the warm-up draw in `race_build.rs`). `gpu_workers::finish` sets the stop, so a load
nobody leaves never takes the new path, and the web build, which never calls it, reads a plain
`false`. A stopped load returns an `Err` through the path a failed load already takes; the
result is dropped unread and nothing above `trace` is logged (`RUST_LOG=oag_raceplay::stages=trace`
prints each checkpoint with its time into the load). The model builders read their textures through
`stages::reader`, which finds nothing once the stop is set, so a track model skips the rest of
its textures instead of decoding them (2048's track model was 4.1 s of a 6 s load, nearly all of
it textures).

**Where the time goes, and what a close waits now.** A load is two stages with a GPU worker each:
`race-load` (the circuit and the grid read from the disc, textures through the sink; HD 2 to 4 s,
2048 2.5 to 6 s, Pulse 0.5 s in a debug build) and `race-build` (the scene: for HD 136 distinct
pipelines and 735 textures, about 6 s; Pulse 3.2 s; 2048 2.2 s). Before the checks a close waited
for the stage it landed in. The exit wait (from the `waiting for GPU workers before exit` line to
the process ending) for a close at a random point of load and build, debug build, NVIDIA RTX PRO
2000 (Blackwell), 20, 18 and 24 runs spread over the whole of each:

| | before | after, worst run | after, next worst |
| --- | --- | --- | --- |
| Pulse | 1.6 s (load alone, one run) | 0.41 s | 0.28 s |
| 2048 | 5.5 s (load alone, one run) | 0.36 s | 0.36 s |
| HD | 4.2 s (load alone, one run); the build alone about 6 s | 1.13 s | 0.49 s |

0.2 to 0.3 s of every figure is the process tearing down after the wait. The HD worst, 1.13 s, was
one run of 24, at load average 3.4, that stopped inside the track's `Drawable` build
(`mesh_render::build`: six pipeline sets of 0.15 to 0.45 s each, the check between them);
ten repeats at the same position on a quieter machine read 0.26 to 0.44 s. Before the check in
`rcs::build_with_options` an HD close read up to 1.66 s: that loop is 0.45 s of the track model.
What is not cut: one pipeline set (up to 0.45 s on HD) and the grid's `oag_livery::load`
(0.4 to 0.6 s, all slots in one call, no check of its own). Method: `--drive` as
`docs/tools/oag-game.md` ("Driving the menus with no window") with a script that ends
`until stage=loading; ticks N` for N from 0 to 3000, a scratch `XDG_*` profile, `RUST_LOG=info`.

With the checks in, the same test ran 30 of 30 clean on the NVIDIA GPU (no `VK_ICD_FILENAMES`),
about 12.5 s a run, no new core. Measured on Pulse, 2048 and HD; Pure and Omega are not measured
(they share the same `load`, `Scene::new` and `build`, so the checks apply, but no close was
timed). Not covered by a test that fails when it is dropped: `stages::reader`, the per-node check
in `rcs::build_with_options`, the warm-up skip, and every `Scene::new` checkpoint after the first.

**A close that does not land.** In 3 of 15 runs of a real X11 window on Xvfb, `WM_DELETE_WINDOW`
sent to the window (the only one, carrying `WM_DELETE_WINDOW` in `WM_PROTOCOLS`) as the load began
was ignored for 30 s while the event loop kept running (frame warnings). A second identical message
from a fresh connection after the 30 s landed at once, 2 of 2. So the harness is not the cause, and
neither are the stop checks (the same loss was seen before they existed): the first close is lost in the
game or in winit's X11 backend, and the runs that lost it ran the whole load on to the race. The
cause is not found; `app.rs`'s `window_event` drops an event while `suspended` is set or the session
does not exist yet, and nothing ties the loss to that. Not fixed.

**A guard lasts as long as the thread** (`Guard::hold_to_thread_end`) where the worker returns GPU
objects. `std` stores a thread's result after the closure has returned and drops it on that thread
if the handle has gone, so a guard local to the closure ends before the views do.

The browser build is threaded since 2026-10-09, for one job: **the race load.**
Before it, starting a Wipeout HD race froze the page for the whole load: the
loading screen never drew, Firefox offered to stop the page, and a reload
mid-load panicked ("Leaving mid-load", above).

### What the load cost, and where

HD EU, the campaign's first event (Talon's Junction, Venom, Assegai), dist
build, headless Chromium 153 on a hardware adapter, 2026-10-09. The gaps
between animation frames (`--stalls`), and a CPU profile (the Chrome DevTools
protocol's `Profiler` over the dist module before `wasm-opt`, so function names
survive):

| | before (inline) | after (worker) |
| --- | --- | --- |
| page frozen at LAUNCH | 5.3 s, then 4.2 s | none during the load; 0.7 to 0.85 s at its end |
| circuit load (`race::load`) | 5.9 s on the page's thread | 1.5 to 1.8 s on a worker, `Race::start` included |
| scene build (`build_race_stage`) | 2.9 to 4.2 s | 0.7 to 0.83 s, page's thread |
| loading screen | never drew | draws and animates its bar |
| load plus build | about 9.5 s, all frozen | about 2.5 s, 0.8 s of it frozen |

The load's 5.9 s before, inclusive:

- **Disc reads, 3.75 s**: 200 synchronous requests for 200 MiB, of which the
  request itself was 2.5 s and the page's byte loop over the `x-user-defined`
  text 1.0 s; a further 1.7 s of garbage collection over the run came mostly
  from those 1 MiB response strings. On a worker the same reads go through
  `FileReaderSync` and return an `ArrayBuffer`, with no text and no loop.
- **Inflate**, 1.3 s (measured with `miniz_oxide`; the build now uses `flate2`'s `zlib-rs`); **parse and decode** the rest, about
  0.7 s.
- **GPU work**: only the texture sink's uploads, about 0.15 s.

The build's 2.9 s (the profiled run): `Scene::new` 1.8 s, of which
`writeBuffer` 1.6 s (140 MiB of vertices and indices, about 88 MB/s; 80
pipelines created in 4 ms, the browser compiles them elsewhere), and
`Race::start` 1.1 s, CPU only (`SpeedPlan::build_within`'s simulated laps). On
the threaded build the same two measured 0.7 s and 0.65 s, and `Race::start`
then moved onto the worker too (below), which is the after column.

Four HD loads in one tab (launch, escape to the campaign page, launch again,
one of them Mallavol): each reached its race, the module's memory read 876,
908, 908 and 908 MiB after them, and the page made no disc read at all between
LAUNCH and the scene being built, every one of the 185 to 207 reads per load
being the worker's (the `web: image fetch ... on a worker` debug line). So the
locks the page shares with a worker (the disc cache, the mount table) are
never contended during a load. Escaping to the menus froze 0.5 to
0.6 s then; "Freezes after the threads" below has its cause and its fix.

### The choice: threads, not resumable steps

The load is CPU work with one exception, the texture sink, so it can move off
the page's thread whole; cutting `race::load` into steps that yield between
frames would mean rewriting one long function into a state machine, and each
step would still freeze the page for as long as its slowest read. Threads also
took the disc reads off the synchronous request, which was most of the cost.
The scene build is GPU work, and wgpu's web types are not `Send` once the
module has atomics (wgpu's `send_sync` cfg drops them whatever
`fragile-send-sync-non-atomic-wasm` says), so it stays on the page's thread.

### How it is built

1. **The module.** A pinned nightly with `-Z build-std=std,panic_abort` (the
   prebuilt `std` has no atomics), `-C
   target-feature=+atomics,+bulk-memory,+mutable-globals`, and linker
   arguments rustc does not add on its own for this target: `--shared-memory
   --import-memory --max-memory=4294967296` and the four TLS exports
   wasm-bindgen sets a thread up with (`scripts/build-web.sh`). wasm-bindgen
   then emits a glue whose `init` takes a memory; the script fails the build if
   it does not (`thread_stack_size` missing from the glue). `wasm-opt` gets
   `--enable-threads`.
2. **A worker is a thread.** `std::thread::spawn` stays unsupported on this
   target even with atomics. `oag_thread::web::spawn` (crate `oag-thread`,
   below every crate that moves work off the frame loop) parks the
   closure in a table and calls the page's `oagSpawnWorker(module, memory,
   id)` (`web/main.js`), which starts `web/worker.js` as a module worker; that
   imports the same glue, instantiates the module on the same memory, and calls
   `oag_worker_entry(id)`, then `__wbindgen_thread_destroy` to hand its stack
   and TLS block back before it closes. No new third-party crate (`oag-raceplay`
   gains `wasm-bindgen` and `js-sys`, already in the build) and no `unsafe`. A
   panic on a worker reaches the page's `oagFatal` through a message.
   `oag_thread::Task<T>` is the cross-target shape on top: `std::thread`
   natively, a worker plus a done flag here.
3. **The page's thread never waits.** `memory.atomic.wait32`, where a
   contended `std::sync::Mutex` ends up, traps there. A `Task` is polled
   through an `AtomicBool` the worker sets after it has stored the result and
   let go of its lock; the disc cache is `try_lock`ed (above); the worker table
   and the audio mixer are locked by spinning on `try_lock`
   (`oag_thread::lock`). The allocator already spins.
4. **No GPU on a worker.** The texture sink is a stub on wasm
   (`mesh_render/texture_sink/web.rs`) and `Texels::Uploaded`, which holds a
   `wgpu::TextureView`, exists only on native, so `race::Loaded` is `Send`. The
   textures then wait on the CPU for the scene build: the module's memory was
   876 to 908 MiB after the HD loads above (`web: module memory ... after the race
   load`, logged once per load), of a 4 GiB ceiling that never shrinks.
   Omega's Tech De Ra, whose BC7 textures were 2.3 GiB at their peak, would not
   fit; no race from a package has been run in a browser ("Packages").
5. **CPU work of the scene build moves too where it can.** `race::Race` is
   `Send`, so the worker also runs `Race::start` on a copy of the setup and
   hands the started race over in `Loaded::started`; `build_race_stage` uses
   it instead of starting one. Native leaves it `None` (its build runs on a
   thread anyway).
6. **The simulation stays single-threaded and deterministic**: nothing in it
   changed, a race started on the worker is the same `Race::start` on an equal
   setup, and the sim suites pass built with the atomics flags ("Verifying
   it").

### The page's thread may not wait

Every std blocking primitive (a contended `Mutex`, a `OnceLock` or `LazyLock`
another thread is initialising, a `Condvar`, `thread::park`, `thread::sleep`)
ends in `memory.atomic.wait32/64`. On the page's thread **Chromium traps** on
that instruction, but **Firefox 159 blocks**: the page stops drawing, nothing
reaches the console, and after a while Firefox warns that "a page is slowing
down Firefox". A Firefox Profiler capture of such a page (the maintainer's
desktop, 2026-11-11, Pulse PSP EU on oag.topaxi.com) shows the page's main
thread in `call to native i32.wait` under `pthread_cond_wait` for 18,680 of
22,508 samples, from 3.84 s to the end, inside winit's animation-frame callback,
8 unnamed wasm frames below it. The published module has no name section, so
which lock was not recovered.

So the build guards every wait (`scripts/web-page-wait-guard.py`, run by
`scripts/build-web.sh` after `wasm-bindgen`): before each `memory.atomic.wait`
the module checks whether it runs on the page's stack (the bottom
`-zstack-size` bytes, the module being linked stack-first; a worker's stack is
allocated above it) and, if so, calls `oag_thread::web::oag_page_would_block`,
which panics into the page's one report: "the page's thread would wait on a
lock another thread holds (function N in this build's page-waits.txt)". `N` is
the waiting function's index in the module before `wasm-opt`;
`pkg/<hash>/page-waits.txt` beside the module names it. Both browsers then end
the same way, in a report a player can copy. `wasm-bindgen`'s own per-thread
start-up and teardown (`__wbindgen_start`, `__wasm_init_memory`,
`__wbindgen_thread_destroy`) are left alone. A `--dev` build guards two
functions (`futex_wait`, `thread::sleep`); a `dist` build more, where
`futex_wait` is inlined.

`scripts/check-web-faults.py`'s `page-wait` case proves it: a worker takes a
lock and keeps it, then the page's thread takes the same one. Without the
guard Chromium shows a generic trap and Firefox freezes (the run's screenshot
times out after 30 s); with it both show the panic above.

What the page's thread shares with a worker it therefore reads with an atomic,
`oag_thread::lock` (which spins there) or a `try_lock`, and it never
`block_on`s a future: a wgpu error scope's answer is a browser promise the
blocked page itself would have to resolve. That was the freeze the profile
caught: a saved screen filter (`[render_profiles."Wipeout Pulse (PSP)"]
screen_filter = "psp-3000"`) made the first frame build the filter inside an
error scope and `pollster::block_on` its pop, so the page froze right after the
`renderer:` line in Firefox (a Private Window, with no saved settings, booted).
The filter is built through `oag_gpu::shader_file::scoped` now, which takes no
scope on the web, and the FSR3 format probe returns its baseline there.
`check-web-faults.py`'s `saved-screen-filter` case boots with that setting and
requires the menus with no report.

### What is still on the page's thread

- **The scene build's GPU half** no longer holds the page for its uploads
  (see below); what is left is the browser compiling the 80 pipelines, which
  shows as a 0.4 to 0.55 s gap between animation frames with the page's own
  thread idle.
- **The boot**: about 1 s between the pick and the first frame (Chromium), of
  which about 0.5 s is synchronous disc reads, 0.16 to 0.24 s the front-end
  music's MP3 decode (`Audio::start_music`, inline then; on a worker since
  2026-10-19, not re-measured in a browser), and the rest inflate and sprite
  sheets. The music survey stays inline in the browser
  (`MusicDiscs::survey_in_background` surveys in place there).
- **Dropping a parked race**, and `boot::worker::MediaWorker`, inline as before.

### Freezes after the threads

2026-10-10, lane `web-freezes`. HD EU, the campaign's first event, headless
Chromium 153 on a hardware adapter, the shipped `dist` build, the walk above
plus an Escape from the race (`--press Escape@62`). Every stall of 300 ms or
more, by run, before and after, interleaved (a1-a3 before, b1-b3 after); the
machine was shared, load average 12 to 73, so only the direction is a result,
not a decimal:

| freeze | before, per run | after, per run |
| --- | --- | --- |
| boot, pick to first frame | 3333, 2217, 3400 ms | 1033, 2017, 2483 ms |
| first menu step after the boot | 967, 850, 850 ms | 383, 650, 733 ms |
| end of the race load (scene build) | 817, 1317, 1400 ms | 550, 917, 433 ms |
| Escape from a race | 750, 1367, 1417 ms | under 300, 400, 250 ms |

Every stall over 100 ms of those six runs, in order, in ms. Before: a1 433, 3333,
633, 200, 967, 167, 817, 750; a2 183, 2217, 383, 850, 150, 117, 1317, 1367, 150;
a3 433, 3400, 600, 850, 117, 117, 1400, 1417, 150. After: b1 1033, 317, 383, 117,
550, 233; b2 150, 2017, 667, 650, 117, 133, 917, 400, 117; b3 183, 2483, 717,
733, 167, 433, 200, 250. Loads at the start of each run: a1 40, b1 20, a2 12, b2
74, a3 51, b3 38. The runs at a load near 8 (a different pair of builds, the
same walk) measured boot 1.6 to 1.8 s before and 1.0 to 1.2 s after, and
Escape 0.6 s before and 0.23 s after. Firefox 155
(presses further apart; stalls of 300 ms or more, because its steady frame gaps
of 100 to 150 ms put a 100 ms cut on nearly every frame; one run each, load 10
and 72): Escape 1745 ms before and 583 ms after, the end of the race load 733 and
617 ms before and 250 ms after, boot 1116 ms before and 950 ms after.

**The scene build.** Profiled with `--profile`, the 0.7 to 1.5 s was
`writeTexture` (0.84 s, the disc-authored BC levels) and `writeBuffer` (0.54 s)
and the cause of the second was not the 140 MiB: 0.5 s of it was thousands of
calls of a few hundred bytes to a few KiB, the three animation buffers of each
of 128 instances in each of the weapon pools (`Drawable::own_animation`), at
about 0.13 ms a call whatever the size. `oag_gpu::deferred_upload` parks every
buffer and texture write the build makes when its scope is open and
`BuildWorker::take` writes them 5 ms a frame (256 KiB a step, a texture level
in row bands), then draws the warmup frame once they have all landed. A parked
write holds its source, not a copy: vertices and indices read from the
drawable's `Arc<Model>`, texture levels from the texture's `Arc`; the module's
memory after the load read 953 MiB before and 969 to 971 MiB after (not
investigated). The scope opens on the
web only, so native stays on the immediate `queue.write_*` it always was and
its load time is untouched. The scene build call itself measured 0.8 to 1.4 s
before and 0.1 to 0.9 s after (0.9 s in the run at load 74); the uploads then take 21 to 29 frames, so the
loading screen is up 0.35 to 0.5 s longer (at 60 Hz) and animates through it.
What is left of the stall is, inferred, the browser compiling the pipelines: the CDP
profile of that stretch has no busy stretch of the page's thread over 150 ms
while the animation frames are 400 to 550 ms apart. wgpu 30 has no
asynchronous pipeline creation to hand that to.

**Escape from a race.** Not GPU teardown. The worker's 200 MiB of race-load
reads went through the same 64-block LRU the page's thread uses, so the front
end's blocks were gone and reopening Cell Selection made 41 synchronous
requests on the page's thread (`send` 0.54 s, GC 0.37 s, the byte loop 0.21 s
in the profile). The page's thread and a worker now each have a cache
(`web_image::Shape`): after the change Escape makes no request at all. The
worker's is 32 MiB where the shared one was 64: its fetches went from 675-682 to
783 a load and `CraftsBuilt` stayed inside the noise (2.2 to 4.1 s before, 2.4 to
5.0 s after), so it was left.

**The picture.** Compared on native at the same tick, which the web cannot
pin: a temporary patch opened the scope around `Scene::new` and drained before
the first frame (HD 205 MB parked, Pulse 84 MB), and `oag-game --race
--screenshot` at ticks 60 and 400 gave byte-identical PNGs with and without it,
for both titles. Native textures arrive through the texture sink and bypass the
deferral, so the BC row bands are covered by `a_block_chain_parks_every_level_
and_drains_in_whole_block_rows` (wgpu validates the bands) and the RGBA
readback test. In the browser the flyby frames at the same wall times match
before and after; the countdown was not reached in that walk.

**Boot.** The chain is `prepare::Pending::windowed`, `boot::load_shell`,
`sprites::read_front_end_first` and `Archives::read_every_name`: 119
synchronous 1 MiB requests (119 MiB) for what is a table of contents, a few
names and a sprite sheet, 0.68 s in `send`, 0.28 s in the byte loop, 0.51 s of
GC, in our code and not the browser compiling the module. The page's cache now
cuts the image into 128 KiB blocks (reads of 512 KiB and over fetched exactly)
and the worker's keeps 1 MiB blocks for the race load's long reads: the boot
makes 307 requests for 38 MiB. Pulse PSP EU raced in the same build (60.2 fps; its scene uploads landed over 7
frames). **Omega and 2048: checked, applies, not run** - the deferral and the
caches are title-agnostic, but no race from a package has been run in a browser
("Packages").

Moving the boot onto a worker is not done: the
front end's loads touch the GPU (sprite sheets, textures), which wgpu's web
types keep on the page's thread, so its result is not `Send` as it stands.

## Sound

Sound plays in the browser since 2026-10-09. Three threads, as on the desktop:

1. **The frame loop** starts, stops and retunes voices on the page's thread
   under the mixer lock (`Output::with_mixer`), which spins there rather than
   wait (`oag_thread::lock`).
2. **The render-ahead loop** (`oag_audio::output::render::Ahead`, the same code
   the desktop runs on its `oag-audio-render` thread) mixes 512 frames at a time
   into a ring, held at the same depth as natively (`MIN_BUFFER`, 60 ms, or two
   and a half frames of the frame cap). Here it runs on a Web Worker.
3. **The audio thread** is an `AudioWorkletProcessor` (`web/audio-worklet.js`)
   that copies out of the ring. It runs no wasm at all: the ring
   (`oag_audio::output::shared_ring`) lives in the module's shared memory with
   a fixed header (read index, write index, under-run count, quanta played),
   and the processor reads it by address through `Atomics`. It never blocks;
   whatever the ring lacks plays as silence, ramped down over 64 frames as the
   desktop callback does, and the quantum is counted. `Output::report_health`
   reads the counters back into the same report the desktop logs.

**Why a worker for the mix, not the page.** The page's thread stalls far longer
than any ring a player would accept: 1.7 to 1.9 s at the boot, 0.55 s on the
first menu, 0.72 to 0.78 s at the end of an HD race load (the scene build), all
measured in the runs below with `--stalls 100`. A mixer on the page's thread
would starve through every one of them; on the worker the HD walk below counted
**0 under-runs**, the front-end music playing on through the loading screen and
the scene-build stall.

**Why not cpal's `audioworklet` host.** It runs the stream's callback, which is
our Rust, inside the worklet: it instantiates the whole module (10 MB) on the
audio thread, our callback calls `Instant::now`, which panics on this target,
and it builds its own `AudioContext` inside `build_output_stream`, which here
runs after an `await`, outside any gesture. The JavaScript processor above is
85 lines and cannot panic.

**The context.** `web/audio.js` owns the `AudioContext`. The module asks for it
(`oagAudioOpen`) when the game opens its audio, after the pick, and builds its
mixer at the context's own sample rate (48 kHz on a real output, 44.1 kHz on
Chromium's fake one; the mixer resamples every source, as natively). A page
that already had a click (the picker's) starts it at once; otherwise the first
key press, click or touch resumes it. Headless Chromium counts the page as
already activated (`navigator.userActivation.hasBeenActive` is true before any
input, with `--autoplay-policy=user-gesture-required` too), so the browser's
own refusal was not reproduced; the resume itself was: a context suspended
through `oagAudioSetPaused(true)` stopped advancing and ran again on the next
key press. A hidden tab suspends the context: the
ring stays full and the worker idles. `?audio=off` opens no context and runs
the null mixer, as `--no-audio` does natively. The audio settings page works
unchanged: SFX VOLUME at 75 scaled the menu's navigation sounds from a 0.297 to
a 0.223 peak in the tap, exactly 0.75.

### What plays, per title

| Title | Effects | Music |
| --- | --- | --- |
| Pulse PSP | menus, race | **plays** (2026-11-29): ATRAC3+ through the page's `libavcodec` module ("Codecs"), the front end's `frontend1.at3` decoded on its worker in 117 ms and looping; a 30 s tap read -19 dBFS on the menu with 0 under-runs |
| Pure | front end | **plays** (2026-11-29): `Data\Music\frontend.at3` looping, 0 under-runs in a 27 s tap |
| Pulse PS2 | front end (race not tried) | front end: soundtrack track 0, in process as natively (45 s tap, -18.5 dBFS, 0 under-runs) |
| HD / Fury | menus, race | front end and race, MP3 through `symphonia` in process |
| 2048, Omega | not recorded (a race not tried) | front-end music: both logged a looping track read and decoded on a worker (2048 ATRAC9 `frontend_stereo.at9`, Omega's Wwise container, 2026-11-28); the output itself was not recorded, except 2048's intro ("Movies", "2048's `.mp4`") |

ATRAC3+ decodes into memory here: a browser keeps no decode cache, and a track
decodes in about a tenth of a second. If the codec module does not load, the music
is absent, logged once at warn and every later track at debug (`audio: no music
(...: ATRAC3+ cannot be decoded here: ...); this music stays absent`,
`oag_music::at3::NoDecoderHere`). Nothing stands in for it. HD's MP3 and Omega's ATRAC9 have no decode cache natively either, so
nothing had to move into memory or OPFS. HD's pre-race fly-over is silent by
the disc's own mix (`PreRace` has music at 0, and the fly-over fires no cues),
so a walk that never presses on from it records 60 s of silence, which is not
a fault.

### Verifying it without speakers

`scripts/web-screenshot.py --audio-wav FILE --audio-seconds S` sets the page's
`?audiotap=S`: the worklet copies exactly what it hands the browser, from its
first quantum, to the page in chunks, and the script writes a 32-bit float WAV
and prints the under-run count. Headless Chromium 153, dev build, 2026-10-09,
`--disable-audio-output` (no stream reached PipeWire):

| Run | Length | RMS | Peak | Under-runs |
| --- | --- | --- | --- | --- |
| Pulse PSP, the walk above to Moa Therma White | 75 s | -15.6 dBFS | 0.0 dBFS | 0 of 25,840 quanta |
| HD, the walk above plus Enter at 62 s and thrust from 68 s | 83.2 s | -21.0 dBFS | -3.0 dBFS | 0 of 28,672 quanta |
| The same HD walk on the `dist` build (`just web`) | 80 s | -21.1 dBFS | -3.5 dBFS | 0 of 27,563 quanta |
| Pulse PS2, boot to its front end | 45 s | -18.5 dBFS | -8.2 dBFS | 0 of 15,504 quanta |

Against the desktop's own WAV (`oag-game --dump-audio`, the null backend, so a
tick-exact render): Pulse's race without its music (`ffmpeg` off `PATH`,
holding thrust) reads -10.5 dBFS against -12 to -17 dBFS a 3 s window in the
browser walk's race, whose driving differs; HD's race after the countdown reads
-17 dBFS in both, and HD's front-end music -20.4 dBFS natively against -21 to
-23 dBFS in the browser. The two cannot be compared sample for sample: the
browser's walk is real time and its presses land on different ticks. The
desktop's dump stayed byte-identical through this change (the four sequences
of `--dump-audio` on Pulse and HD, front end and race, hash for hash).

**Firefox, measured at the output** (2026-11-30, Playwright's Firefox 159 headed
on a private compositor, `dist` build, Pulse PSP EU, a private PipeWire holding
one null sink and no hardware): the intro's track decoded in the page
(3,543,040 samples, `s16le` FNV-1a `59568250d4557f39`), the worklet ran at 48 kHz
with 0 under-runs, and the sink's monitor held what the tap held (correlation
1.0, gain 1.0, peak -7.6 dBFS). A silent intro was reported in
Firefox that day, and later reported to play, with the cache suspected ("Hosting"); the
cause was not established.

**A context that cannot start freezes the intro** (same Firefox and build,
stock autoplay prefs, the page booting itself with no input): the context stayed
`suspended` with 0 quanta, and the intro, which its own track clocks, held a
black first frame for the 23 s watched. One Enter resumed the context and the
same press skipped the intro. A pick through the button runs with the sound
started; whether a file dropped from a file manager gives the page activation
was not tested.

## Movies

The PSP's movies play in the browser since 2026-10-09: on Pulse PSP EU the
boot intro (`Intro.PMF`, capped at 260 frames as natively) and the menu
backdrop (`Backdrop.PMF`, 270 frames, looping), in headless Chromium 153 and
Firefox 155. Natively a movie is decoded by a linked `libavcodec` (ADR-0105),
which the web build does not link yet; every browser it runs in decodes H.264,
which is what a `.PMF` holds.

**How.** `movie::open` demuxes the `.PMF` as natively; on wasm, where the
native path would open `libavcodec`, `movie/webcodecs.rs` builds a `FrameStore` whose
`VideoDecoder` is the browser's WebCodecs `VideoDecoder`, driven through
`web/movie.js`:

1. `oag_video::chunks::Stream` cuts the H.264 into one `EncodedVideoChunk` per
   picture, with its key flag and presentation time. A `.PMF` goes in Annex B
   with no `description` (`oag_video::pmf::access_units`, where `frame_count`
   counts; 2048's `.mp4` is "2048's `.mp4`" below): the first unit carries the
   SPS and PPS in band and is an IDR picture, which
   `movie_access_units_ground_truth.rs` checks on all three
   Pulse PSP movies (Intro 1,200 units, 71 IDR; Backdrop 270, 5; the dev/pub
   reel 260, 9; all `avc1.4d4015`, Main profile, level 2.1).
2. Frames come out in display order and are **counted, not timed**: the n-th
   frame out since a reset is frame n. Up to 8 pictures are in flight (chosen,
   not measured); after the last unit the decoder is flushed so it lets go of
   any it holds back. A loop's wrap or a reopened menu resets it: a new
   decoder, from the first unit.
3. Each `VideoFrame` is copied out as planes (`copyTo`) and closed, and the
   module takes them as I420, the format `upload_frame` and `video.wesl` read
   natively. Chromium hands out `I420`; `NV12` is split into two planes.
   **Firefox 155 hands out `BGRX`** (with `hardwareAcceleration:
   "prefer-software"` too), converted to RGB with **BT.709** limited range
   (its `colorSpace` says `matrix: "bt709", fullRange: false`; the PSP's
   streams signal no colour description, and Chromium's I420 frames report
   `smpte170m`). The module inverts the matrix the frame names
   (`movie/planes.rs`) to recover the stream's own samples, which `video.wesl`
   draws as BT.601 as natively: close to the native frame, not equal to it.
   A frame with no format at all is copied out as RGBA the same way.
4. **Nothing waits.** The decode runs on the browser's threads and its output
   arrives on the page's event loop between frames. The web's `movie::Feed`
   has no worker (natively a thread decodes into its ring): `take_upto` polls
   the store once a frame, and a frame not out yet is `movie::Pending`, retried
   on the next poll. The ring, the epoch and the pacing are the native ones;
   the movie clock is the same `Player` position.

**Why planes and not `copyExternalImageToTexture`.** wgpu 30's web backend has
it, for a `VideoFrame` (`ExternalImageSource::VideoFrame`), but it writes RGBA
the browser colour-converted into an RGBA texture, which `video.wesl` does not
read. The copy keeps one format and one shader, and frames comparable byte for
byte with the native decode; a 480x272 frame is 196 KB, at 30 frames a second.

**Checked, headless, 2026-10-09** (`?log=debug` logs an FNV-1a hash of frame
30's luma plane and the mean of each plane, `movie: <key> frame 30 luma fnv1a
...`; native's then from the AV1 cache, and the same from `ffmpeg` on the H.264):

| Frame 30 | Chromium 153 | Firefox 155 | Native |
| --- | --- | --- | --- |
| Intro, luma hash | `8b671cb032854bb6` | `05d5306bfa75b6d8` | `8b671cb032854bb6` |
| Intro, mean Y / Cb / Cr | 98.73 / 142.41 / 95.04 | 98.52 / 141.81 / 95.15 | 98.73 / 142.41 / 95.04 |
| Backdrop, luma hash | `b64ab88564c708a8` | `91fd55cb81c01a29` | `b64ab88564c708a8` |
| Backdrop, mean Y / Cb / Cr | 20.84 / 132.38 / 114.41 | 26.72 / 130.39 / 121.10 | 20.84 / 132.38 / 114.41 |

So Chromium's frames are the native ones, byte for byte, and the index is
right. Firefox's are its RGB round trip: the intro within 0.6 of native on
every plane. The backdrop is darker than video black in places (luma below 16),
which RGB clips at 0 and nothing can recover; converting the native frame to
RGB and back by the same path gives Y 25.7 and Cr 121.0 at best, which is what
Firefox shows. Before the matrix was read off the frame (BT.601 assumed), the
intro's mean luma was 5 low in Firefox. Screenshots over the intro show
its successive screens (SYSTEM STARTUP, CONTROL SYSTEM BIOS, WEAPONS SYSTEMS
ANALYSIS, ENGINE CORE ENABLED), and the backdrop's rays and ship pass move
behind Language Selection and the title, as natively. **Enter skips the intro**
to Language Selection, as natively, in both browsers. The backdrop logged
`rewound after 270 frame(s)` at each wrap, every frame of the loop decoded, in
both. The boot's one stall after the pick (1.1 to 1.4 s, Chromium) is the one
"What is still on the page's thread" names; no new one, and the race in the
walk above still runs at the 60 fps cap. Dropped frames at the display (the
ring's skip-ahead) are not counted.

**A browser that cannot decode it.** A decoder error (a browser built
without H.264, a frame format nothing here reads) is an absence, not a stop:
natively a failed decode is a broken cache file and ends the frame loop, but a
browser may lack the codec altogether. The movie logs `movie: <key> has no
picture in this browser: <why>` once at warn and answers `Pending` from then
on, so its screen draws no picture and the sequence runs on the player's clock
as it would with none. Checked by forcing `avc1.ffffff` in a copy of the
built page: both movies warned once (`NotSupportedError: Unknown or ambiguous
codec name`), the intro screen stayed black, Enter skipped it, and Language
Selection drew with no backdrop.

**Sound.** A `.PMF`'s ATRAC3+ track decodes through the page's `libavcodec`
module ("Codecs") when the movie opens: Pulse PSP EU's `Intro.PMF` to 3,543,040
samples, the native count, and the intro clocks its picture by it as natively
(`audio: LogoFMV's own track, 40.17 s, clocking the picture`). HD's Bink tracks
decode as natively, from the packets cut out of the movie (`bik.md`, "The audio
is inside the video file"). `StudioLiverpool_fury.bik`'s track 0 decoded to
9.32 s in a browser when the whole file was handed to the decoder; the packet
route makes the same decoder call and has not been re-run in a browser. A module that does not load
leaves the movie silent and the loader report says why.

| Title | Movies in a browser |
| --- | --- |
| Pulse PSP | **play**: intro, backdrop (Chromium byte-equal, Firefox through its BT.709 RGB) |
| Pure PSP EU | **plays**: the dev/pub reel `IntroMovieP1_EU.PMF` after Language Selection, frame 30 `a6112c4ced558bc4` in Chromium, the native hash; its other reels are `.PMF` too and were not reached |
| Pulse PS2 | **play** through the `libavcodec` module (2026-11-29): `INTRO640.PSS` (MPEG-2, 640x448, 1,141 pictures) and `BG640.IPF` (IPU, 270) behind the menus |
| HD / Fury | **plays** through the `libavcodec` module (2026-11-29): `StudioLiverpool_fury.bik` (Bink, 1920x1080, 558 pictures) with its sound |
| 2048 | **plays** (2026-11-30): `intro.mp4` (H.264 and AAC), "2048's `.mp4`" below. Chromium only |
| Omega | none: it ships no movie at all (checked, differs, `docs/formats/mp4.md`, "The audio decodes in process"), and the module is never fetched (2026-11-29) |

### 2048's `.mp4`

Since 2026-11-30. The samples go to the same decoder as a `.PMF`'s, as the
container frames them: length-prefixed NAL units, configured with the `avcC`
record as `description`, key chunks from `stss` and presentation times from
`ctts` (`docs/formats/mp4.md`, "What a browser is fed"). The codec string comes
from the parameter set, `avc1.640028` on `intro.mp4`: the record's own profile
bytes are wrong ("What `avcC` says"). `every_mp4_on_the_disc_reads_its_own_header`
checks the chunk list on all 26 files natively. The AAC track decodes as
natively (`oag_music::aac`, pure Rust) from the packets cut when the movie
opens, and clocks the picture. Neither the picture nor the sound uses
`oag_av.wasm`.

**Checked in headless Chromium 158** on the EU base `.vpk`
(`scripts/make-test-vpk.sh`), the `dist` build, from the boot through the title
screen (2026-11-30):

- The intro plays through, 2,984 pictures with B pictures reordered by the
  decoder. Frames 30, 31, 600, 1,500, 2,400 and 2,900 have the same luma hash
  as FFmpeg's decode of the file (a temporary probe logged them; the shipped
  build logs frame 30, `bdf74b6e03c1444a`). Screenshots at three points show
  the banked road, a 1965 prototype with its blueprint card and the race
  footage, then the title screen after it ends.
- **No `oag_av.wasm` request** in the whole run: a server log of every request,
  workers' included, from the pick to the title screen's looping music.
- **Boot:** the movie opens and its 99.5 s of AAC decodes on the page's thread
  inside the boot's one long stall (the `the boot's movies took` line read 2.08 s:
  intro 1.84 s, intro sound 0.24 s).

| AAC, 9,555,968 samples (`s16le` FNV-1a, `oag_music::aac` at debug) | Hash |
| --- | --- |
| Desktop, x86-64 | `bf8b2a5eda29e4d9` |
| Chromium, wasm32 | `a4989692175044c3` |

Compared sample by sample (a temporary probe took the page's PCM out), 487
samples differ, by 1 LSB at most, the first at 2.77 s. The output is the intro:
a 40 s tap of the worklet (`--audio-wav`) holds the desktop PCM from tap second
4.27 at correlation 0.9996 (gain 0.31, the volume setting), 0 under-runs.

**Frame gaps while it plays**, on a 24-thread machine shared with other work,
`--stalls 40` (animation frames) and the game's own `frame: N ms` warning:

| Run, 2026-11-30 | Load average | Animation-frame gaps over 40 ms | Game frames over 40 ms |
| --- | --- | --- | --- |
| Under the gate lock | about 10 | none | none; no animation-frame callback over 25 ms |
| Under the gate lock | 16 to 21 | one of 50 ms | 7, worst 56.8 ms |
| Unlocked | 28 to 38 | none | 8 to 11, worst 59 ms |

So the movie holds its frames on a machine with room, and a loaded one drops a
few a minute. A control with the intro skipped at load 5 to 10, sitting on the
title screen, also had none after the boot; no control was run on a loaded
machine, so how many of those misses are the movie's is not known.

The shared `.PMF` path was rerun after the change: Pulse PSP EU's intro and
backdrop still log the native frame 30 hashes above.

**Not checked:** Firefox and WebKit, a slow machine, a USA package
(`introAS.mp4`). The other 25 `.mp4`s (ship unlocks, season recaps, best-bits
reels) now take the same path and none was reached in a browser.

**Why the PS2's and HD's go through the module.** The WebCodecs codec registry
(https://www.w3.org/TR/webcodecs-codec-registry/) names AV1, AVC (H.264), HEVC,
VP8 and VP9 and nothing else: no MPEG-1/2 video and no Bink.
`VideoDecoder.isConfigSupported` agrees in both browsers: `avc1.4d4015`,
`av01.0.04M.08` and `vp09.00.10.08` true, `mpeg2video`, `mp2v`, `mpeg1video` and
`bink` false. So those decode in the page's `libavcodec` module, through the same
`movie::libav` frame store and `oag_video::packets` demuxers as natively, on the
page's thread through the inline `Feed` ("Codecs").

## Codecs

What WebCodecs does not decode, FFmpeg's `libavcodec` does, as natively
([ADR-0107](../architecture/adr/0107-the-web-decodes-disc-codecs-through-a-separate-libavcodec-module.md)):
ATRAC3+ (Pulse's and Pure's music and `.PMF` sound), Bink audio, and the PS2's MPEG-2
and IPU and HD's Bink pictures. H.264 stays on WebCodecs ("Movies").

**A module of its own.** `scripts/build-web-avcodec.sh OUT.wasm` builds `oag_av.wasm`:
the tarball `crates/avcodec/build.rs` pins, configured for `wasm32` (`--target-os=none
--arch=wasm32 --disable-asm --disable-pthreads`) with the decoders `atrac3p`,
`binkaudio_dct`, `binkaudio_rdft`, `mpeg2video`, `ipu` and `bink`, and the desktop's shim
`crates/avcodec/shim/oag_av.c`, linked as a WASI reactor against `wasi-libc` and
compiler-rt. The whole toolchain is the wasi-sdk-34 release for the host (clang 23,
`wasm-ld`, `llvm-ar`, the builtins and the sysroot; SHA-256 per host pinned in the
script), so a local build and `pages.yml`'s use the same compiler and the host needs
none. The script unpacks 236 MB of the 192 MB download into `target/web-avcodec/wasi`.
A build from empty caches took 43 s, and `target/web-avcodec/cache` keeps it. `scripts/check-web-avcodec.mjs` then opens every decoder by name under Node,
and the build fails on one that does not open; configure ignores a misspelt
`--enable-decoder` without a word. `scripts/build-web.sh` runs it and puts the module in
`pkg/<hash>/`, inside the hash.

| `oag_av.wasm` (2026-11-29) | Bytes | gzip -9 | brotli -q11 |
| --- | --- | --- | --- |
| The six decoders, `-O3` | 764,428 | 313,539 | 250,517 |
| The same with `h264` | 1,784,206 | 533,411 | 395,582 |

**Loaded on first use, once per realm.** `web/avcodec.js` defines each shim function as
a global of the same name, and `oag-avcodec`'s `web` feature calls them in place of the
linked shim (`crates/avcodec/src/web.rs`). The game's code above it is the native code:
`oag_music::inprocess`, `movie::libav`. The first decoder opened on a thread fetches the
module synchronously (the callers are synchronous) and compiles it, in that thread's
realm: the page, or a Web Worker (`web/worker.js` imports `avcodec.js` too). In Chromium
158 that took 11 ms on the page and 5 ms on the menu-music worker, whose fetch the HTTP
cache served. A title that needs none of these codecs never fetches it: Omega
booted to Language Selection with no request for it, and 2048 EU booted through
`intro.mp4` to its title screen with no request for `oag_av.wasm` (2026-11-30).
The loader, `avcodec.js` (7.8 KB), is fetched by the page and the worker as on
every title. A module that will not load is not
retried, and the music or picture is absent as before.

**Bytes before the menu** (dev builds, uncompressed, every request of the page and its
workers, headless Chromium 158, 2026-11-29):

| Run | Before | After |
| --- | --- | --- |
| The page, nothing picked, 5 s | 192,988 (7 files) | 202,456 (8): `avcodec.js` 7,861, glue +1,510 |
| Pulse PSP EU, 20 s, past the intro | 47,732,635 (15) | 48,569,820 (17): `avcodec.js`, `oag_av.wasm` 764,428 once |

**What it decodes, against the desktop.** Pulse PSP EU's `frontend1.at3` (2,613,248
samples) decodes to the same PCM in Chromium 158 and in Node (`s16le` FNV-1a
`3b21b2a64ce5c62f`, which `oag_music::at3` logs at debug natively and here). It is within
1 LSB of the desktop's, not equal: 1,658 samples differ from an x86-64 build with NASM,
the first at 0.098 s, and 38 from the same build's C paths (`OAG_AVCODEC_C_PATHS=1`),
the first at 2.46 s. The module has no SIMD. Its pictures were checked by eye only: the
PS2 intro's screens and HD's reel move as natively.

**Where it runs.** ATRAC3+ music decodes on the worker that reads it. A `.PMF`'s track
and a Bink movie's decode on the page's thread when the movie opens, and their pictures
decode there too, through the inline `Feed`, a few at a time as the ring empties. Pulse
PS2's boot movies opened in 1.15 s against 1.05 s before (two runs each), and HD's 1080p
reel played with no frame gap over 40 ms on this machine.

**Relinking (LGPL).** Build a module from a changed FFmpeg with
`OAG_FFMPEG_SOURCE_DIR=<tree> scripts/build-web-avcodec.sh oag_av.wasm` and put it in
place of `pkg/<hash>/oag_av.wasm`. It exports the shim's C functions, `malloc` and `free`,
and imports only `wasi_snapshot_preview1`. The LICENCES screen lists FFmpeg, wasi-libc
and compiler-rt on the web (`licences/FFmpeg-NOTICE.txt`, `licences/wasi-libc-NOTICE.txt`).

## Official mods

The page carries every official mod (`assets/mods/official`, the
`OpenAntiGrav/official-mods` submodule, which a web build needs checked out). A
page has no folder to search, so the mods travel as zips:

1. `scripts/pack-web-mods.py` (run by `build-web.sh`) stages the tree as the
   desktop packages do (`stage-official-mods.sh`), audits it with
   `check-leakage.py --dir`, and writes one zip per mod plus `index.json` into
   `pkg/<hash>/mods/`. A zip leaves out the mod's `README.md`, the screenshots
   it shows and the `guest/` and `src/` build sources, so the six are about
   170 KB (2026-11-30): detonator-pulse 46 KB, slipstream 115 KB, rocket-fx 7 KB,
   remix 3 KB, rebalance 0.8 KB, hd-medals 0.6 KB. The audit runs on the unpacked tree because it cannot see
   into a zip. `just check-web` packs them once into a temporary folder.
2. `web/main.js` fetches them after the module loads and before it boots
   (`add_mod`, `oag_mod::register_packaged`). One that will not fetch is left
   out with a console warning.
3. `oag_mod::load` opens them after the search path, with the same checks as a
   mod on disk. An entry is read by opening the zip afresh over the shared bytes,
   so no lock is shared between the page's thread and a load worker ("The page's
   thread may not wait").

MODS lists them as a desktop does, with two differences
(`oag_game::mods::build_limits`):

- **A mod that needs a disc the page cannot have is not offered**, because the
  page reads one image. HD Medals (`needs-titles = ["wipeout-hd"]`, for Pulse) is
  therefore absent from a Pulse image, where a desktop lists it with a NEEDS line.
  RACE REMIX (`needs-title-count = 2`) is absent from every image: no MODS entry,
  no REMIX row. A desktop offers it with any number of discs.
- **A mod that is only a WebAssembly module is listed dimmed**, with THIS BUILD
  CANNOT RUN MOD CODE: the web build has no `extensions` feature. That is
  Slipstream. A mod with tracks, campaigns or fallback entries beside a module
  stays on. The same applies to any build without the feature (iOS).

Checked in headless Chromium on the `dist` build (2026-11-28,
`web-screenshot.py`). **Pulse PSP EU**: MODS listed the built-in extras, Pulse
Detonator ON and Slipstream dimmed, with neither HD Medals nor Race Remix, and
the main menu had no REMIX row. Turning Detonator off there took DETONATOR out
of the MODE row. A
Detonator race on Talon's Junction White flew the mod's own hull, the loader
logging each layout, weapon table, HUD and hull entry as `answered by the mod
oag.detonator-pulse (detonator-pulse.zip)`. Red pads filled an EMP pip, the
cannon took the clip from 15 to 3 before a stage refilled it, and the score
reached 200. **Wipeout HD**: MODS listed the extras and Slipstream dimmed, with
no HD Medals, Detonator (both for Pulse only) or Race Remix, and RACEBOX held
REPLAYS alone.
`crates/game/tests/web_official_mods.rs` holds the loader and the two rules; the
mode itself is `oag-raceplay`'s `detonator_ground_truth`.

A player's own mods cannot be added to the page. **Omega and 2048: checked,
applies**: the zips and rules are title-agnostic, and a boot from a package logs
them (2026-11-28); no mod was exercised there.

## What is missing

- **Mod shaders, with every mod module.** The web build has no `extensions` feature, so no
  race there runs a module or lists a shader (MODS says so, "Official mods"); `oag_fx::mod_shader` compiles in it unchanged
  (`cargo check --target wasm32-unknown-unknown -p oag-game --no-default-features --features web
  --lib`, 2026-11-04). WGSL is WebGPU's own language; run in a browser it is
  untried, and there the device's refusals reach the browser's log and not the load report
  ([`mod-shaders.md`](../architecture/wasm-extensions/mod-shaders.md)).
- **Images over about 2 GB in a browser without synchronous slice reads.**
  The fallback copies the whole image into the module's memory, which wasm32
  caps at 4 GiB. Every browser tried reads slices (Chromium, Firefox, WebKit).
- **The key path beyond Chromium.** Firefox and WebKit were not tried with an
  encrypted image, and the decrypt cost is measured on a dev build only.
- **Racing from a package.** One Omega circuit raced headless from its base package, and one
  2048 campaign circuit traps (both "Packages"). Omega was raced from its base and patch
  packages and 2048 from its `.vpk` set in a browser (2026-11-30, not recorded
  here). The
  split-screen recording path (`scene/split_record.rs`) still spawns a scoped
  thread, which a browser refuses.
- **Sound in Firefox and WebKit, and on a real output device.** The worklet ran
  in headless Chromium on its fake sink only.
- **2048's movies in Firefox and WebKit.** `intro.mp4` plays in Chromium
  ("Movies"); the other browsers' frames from an `avcC`-described stream are
  untried.
- **Movie pictures from the codec module decode on the page's thread** ("Codecs"):
  no frame gap over 40 ms on HD's 1080p reel here, not measured on a slow machine.
- **Ghosts and pilot files** last one tab; settings and records persist.
- **Untested inputs.** gilrs's Gamepad API backend is compiled in and not tried
  with a pad; touch is not tried. The keyboard and the mouse work.
- **Other titles in the browser.** Pulse PSP and HD race (Chromium and
  Firefox, headless); Pulse USA PSP races (Chromium, 2026-10-09); Pulse PS2
  and Pure PSP play through the front end and race (play,
  2026-10-10; browser not recorded). HD drew its race with no Tint error on the one circuit tried.
- **Firefox draws slowly**: 9 to 14 fps in a race in headless Firefox 155,
  against Chromium's 60 on the same machine, and the same before threads
  (Pulse, Moa Therma White: 12.2 fps on the single-threaded module, 12.4 on
  the threaded one). Not investigated.
