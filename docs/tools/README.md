# Tools

| Tool | Status | Purpose |
| --- | --- | --- |
| [`oag-unpack`](oag-unpack.md) | working | Inspect and extract disc images |
| [`oag-view`](oag-view.md) | **working** | Display assets from a disc image; headless screenshots |
| `oag-convert` | M1 | Convert assets to standard formats |
| [`oag-trace`](oag-trace.md) | **working** | Compare a simulation run against a trace from the original |
| [`oag-game`](oag-game.md) | **working** | The engine itself: the front end, and the race its `Launch Game` starts |
| [Modding guide](modding.md) | **working** | For a player: where mod, track and pilot files go on each OS, and one short task each (Workshop track, own track, AI pilot, menu-row mod, packaging) |
| [gamepads](gamepads.md) | **working** | `oag-game --probe-pad`, the pad lines in the log, and how an axis that rests off centre is ignored |
| [mods](mods.md) | **working** | A mod is a folder, `.zip` or `.oagmod` of menu rows (and later tracks, craft, pilots): the manifest, `parent`, packaging, `just pack-mod` |
| [licences](licences.md) | **working** | What the shipped game links or carries, the LICENCES screen's data: `just gen-licences`, `just check-licences` |
| [Blender add-on](blender.md) | **working** | Author a custom track in Blender and export this project's track file; headless round trip |
| [autopilot planning](autopilot-planning.md) | **working** | Plan an input script that drives to a point on the track, offline in our simulation or live in the emulator |
| [frame comparison](frame-compare.md) | **working** | One frame of the original and one of ours from the same captured state: teleport, capture, render, diff |
| [compare page](compare-page.md) | **working** | A static page of original-vs-ours screenshot pairs for human review: split slider, onion skin, side by side, difference; per-title capture recipes and status; a locked `publish-compare` (`just compare-page`) |
| [render bench](render-bench.md) | **working** | A whole race per title, drawn frame by frame headless, with per-frame CPU, GPU and pipelined frame time, percentiles, a reproducible result file and a comparison command (`just bench-render`, `just bench-compare`) |
| [tick instructions](tick-instructions.md) | **working** | CPU instructions a race tick costs, one build against another, on a busy machine (`scripts/tick-instructions.py`) |
| [in-game benchmark](in-game-benchmark.md) | **working** | The same fixed race flown in the window with the player's settings or a named preset, ending on a stats screen (average FPS, 1 % and 0.1 % lows, frame-time median, P95, P99, worst, frames over the refresh budget, settings, device) and a result file `just bench-compare` reads (`oag-game --benchmark`, BENCHMARK, the graphics page's RUN BENCHMARK) |
| [texture packs](texture-packs.md) | **working** (fetch and deploy; not drawn yet) | Fetch the PPSSPP texture packs for Pulse and Pure at a pinned commit, link them into a PPSSPP install, carry them to a Deck or phone |
| [RPCS3 harness](../reverse-engineering/rpcs3-debugger.md) | **working** | Boot, drive and observe a PS3 title under RPCS3: headless boot, `TTY.log`, the GDB stub, and the two input gates that fail silently |

[Packaging](packaging.md) covers `just appimage` and `just appimage-portable`:
the engine as one file that runs on a Steam Deck, why AppImage rather than
Flatpak, the glibc floor that makes the second recipe necessary, how a packaged
build finds the player's own disc image, and the gamepad mapping.

[Android](android.md) covers `just apk`: a NativeActivity build of `oag-game` for
arm64 phones, how to install it, where the disc images go, and what a first pass
does not do yet.

[iOS](ios.md) covers `just ios-app`: the unsigned `.app`/`.ipa` the release workflow builds, how a player signs and installs it, and where the disc images go.

[macOS](macos.md) covers `just mac-app`: the `OpenAntiGrav.app` bundle the nightly
builds on a GitHub runner, its unsigned first launch and the signing hook.

[The web build](web.md) covers `just web`: `oag-game` for the browser on
WebAssembly and WebGPU, the page that reads the player's own image in the tab a
slice at a time, the race load on a Web Worker over shared memory, the
workflow that deploys it to Cloudflare Pages, and what is not there yet (sound,
movies).

[The console converter in a browser](web-converter.md) covers the page that turns a
player's disc into the 3DS program's data folder.

[Running under Wine / Proton](wine.md) covers `just wine-run` and `just wine-check`; [Testing on a Windows VM](windows-vm.md) drives a real Windows guest over SSH.

[Releases and CI](releases.md) covers the two GitHub workflows: what `ci.yml` gates, and
what `release.yml` builds (artifact names, the zero-game-content check, how a
release is cut).

[Get a working image from your own copy](your-own-images.md) is the player's page: which file or folder each title needs, and the route to it from your own copy.

All are run through `just` for convenience:

```sh
just unpack info data/images/pulse-psp-usa.chd
```

or directly:

```sh
cargo run -p oag-tools --bin oag-unpack -- info data/images/pulse-psp-usa.chd
```
