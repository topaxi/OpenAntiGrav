# Releases and CI

Two workflows live in [`.github/workflows/`](../../.github/workflows/):
`ci.yml` gates every push and pull request, `release.yml` builds the downloads.
Neither is verified by pushing: the rule is that members never push,
tag or trigger a run, so both were checked with local builds and a clean-container
rerun of the same commands (see "What was verified" below).

## ci.yml

| Job | What it runs | Notes |
| --- | --- | --- |
| `check` | `fmt`, `clippy -D warnings`, `nextest --workspace`, the Python ratchets | No `data/` on the runner: every disc-backed test is `#[ignore]`d or skips. Installs `libpipewire-0.3-dev`, `libasound2-dev`, `libudev-dev`, `libclang-dev`, `pkg-config`, `nasm` - the list `packaging/appimage/Containerfile` already uses. Caches the FFmpeg build `oag-avcodec` makes (`OAG_FFMPEG_CACHE_DIR`, `actions/cache` keyed on the compiler's `--version`, `crates/avcodec/build.rs` and `build/*.rs`), as `msrv`, `web-shaders` and the release's Windows (`clang-cl`) and Android (NDK and host clang or `cc`) jobs do. The key has to be as fine as the build script's own ([atrac3plus](../formats/atrac3plus.md), "libavcodec in process"): a hit is never saved again, so a coarser one rebuilds FFmpeg on every run after a runner image moves its compiler. |
| `docs` | `scripts/check-doc-links.py` | |
| `msrv` | `cargo +1.100.0 build --workspace` | The floor is **1.100**: the code calls `str::trim_prefix`, `str::trim_suffix` and `bool::toggle`, stabilised in 1.100. `Cargo.toml`'s `rust-version` says the same. Lowering it means undoing those call sites (the shader linker `wesl` 0.6 alone needs 1.97.1); raising it is free, but then `rust-version` and this job move together. The pinned toolchain is one release ahead, so this job is what keeps newer calls out. |
| `determinism` | the three `*_determinism_report` examples and the four `determinism` test suites, release and debug, on Linux, Windows and macOS | Never edit a reference constant to make it pass. |
| `leakage` | `scripts/check-leakage.py` | |

Pinned toolchain: `rust-toolchain.toml` (1.101.0). `ci.yml` installs the same
version, so rustup never downloads a second toolchain mid-job.

### Why every run on `main` was red (at least since 2026-08-28)

Every run the API returned (the oldest 399, 2026-08-28 to 2026-10-06) failed, for
independent causes, none a real regression in the simulation:

1. `check`: `alsa-sys` could not find `alsa.pc`; the runner image no longer ships
   `libasound2-dev` and `oag-audio`'s `cpal` needs it besides PipeWire.
2. `msrv`: `rust-version = "1.88"` was a promise nothing kept after `wesl` 0.6
   (rustc 1.97.1) joined the build.
3. `determinism` (all three OSes): the workflow ran `--example determinism_report`,
   but commit `554b0977d` (2026-09-11) renamed the three examples to
   `core_`/`physics_`/`ai_determinism_report`. The job has died at its first step on
   every run since, so **Windows and macOS have not compared a hash against the
   committed reference for about 26 days** (the four `determinism` test suites
   never ran). The first green run of the fixed job is the real cross-platform
   test; a mismatch there is a finding to report, not a constant to update.
4. Hidden behind the `alsa-sys` stop, found by running the `check` job's commands
   in a clean container with no `data/`:
   - `talons-junction-clean-lap.csv` was never tracked, so three `oag-trace` tests
     panicked on a runner ([ADR-0046](../architecture/adr/0046-test-referenced-traces-are-tracked-in-git.md));
     it is tracked now.
   - `oag-mesh`'s `psp_slope_lod` read a no-GPU sentinel (`usize::MAX`) as a pixel
     count; it now skips without an adapter like the rest of the file. If the
     runner image has lavapipe those GPU tests run there instead of skipping.
   - Raising `rust-version` to 1.97.1 turns on clippy's `manual_isolate_lowest_one`;
     `gxt.rs` and four examples now use `isolate_lowest_one()`.

### What the first repaired runs found (2026-10-07)

Runs 37595443950, 37599197810 and 37599357599, after the fixes above:

- `check` died during `cargo nextest run --workspace`, 24 minutes into the job, with the
  runner's own `No space left on device` (an annotation on the job, no step log).
  Run 37599197810's `check` failed the same way with a log this time: the
  runner warned "Free space left: 29 MB" and `ld` died with a bus error
  linking `oag-trace`, while the build was still at `oag-game`/`oag-view`.
  The job now frees the runner's unused toolchains first and builds with
  `CARGO_PROFILE_DEV_DEBUG=0`/`CARGO_PROFILE_TEST_DEBUG=0`. The steps after
  nextest (dependency rules, transcendentals, size, names, captures, handover,
  strings) have still never run on GitHub; they pass locally under `just`.
- `determinism` failed `oag-core`'s reference on macOS and Windows: the probe's
  deliberate platform `sin`, see
  [determinism.md](../architecture/determinism.md#2026-10-07-the-core-probes-own-sin-is-the-first-cross-platform-failure).
  Every later determinism step now runs even after a red one (`if: !cancelled()`),
  so one push shows every stage on every OS.

`ci.yml` also pinned 1.98.0 against `rust-toolchain.toml`'s 1.99.0; rustup's override
meant it only cost a second download, but both said 1.99.0 afterwards, and both say
1.100.0 now.

### What the bump to 1.100.0 turned on (2026-11-13)

The pin, `rust-version` (now 1.100), `ci.yml` and `release.yml` all moved together.

- clippy's `needless_range_loop` now also fires on `for slot in 0..n` when the
  indexed place is a field path (`race.core.sim.world.ships[slot]`), where it used to
  need a plain local. 86 sites in the default build, 79 of them in tests, plus one more test site behind the `ballisticng` feature. The seven in shipped code
  iterate (`iter_mut().enumerate().take(n)`); the tests index several parallel
  slot arrays with one slot, so each test binary and test module tree carries
  `#![allow(clippy::needless_range_loop)]` at its root, and nowhere else.
- `needless_nonzero_get` (`index % every.get()` in `oag-trace`) and two
  `needless_range_loop` sites in `oag-rcs`' GCN decoder were fixed in place.
- `[workspace.lints.cargo]` sets `unused_dependencies = "warn"`. It reads the
  build as compiled, so it caught `oag-mobile`'s `log` (iOS only; now a
  `cfg(target_os = "ios")` dependency) and `oag-schema`'s `toml` (only the
  `validate` feature and the tests use it; now optional behind `validate`, with a
  dev-dependency for the tests). It skips dev-dependencies and a dependency only
  tests use, so `just check-unused-deps` (cargo shear) stays. A cargo lint is not
  turned into an error by `-D warnings`, so this one only warns.
- `str::trim_prefix`/`trim_suffix` replace `strip_prefix(p).unwrap_or(x)`, and
  `bool::toggle` replaces `x = !x`.

### The bump to 1.101.0 (2026-12-24)

The pin, `ci.yml` and `release.yml` moved. `rust-version` and the `msrv` job stay at 1.100:
the AUR package builds with Arch's own `rust`, 1.100.1 on that day, and nothing in the code
needs 1.101 yet. They move together once Arch has it.

- `#[optimize(speed)]` does nothing in a build at `opt-level = 3`: it only lifts a global
  `s` or `z` for that function ([rust#165592](https://github.com/rust-lang/rust/pull/165592)).
  `#[optimize(size)]` on code that runs rarely is the form that can help a small instruction
  cache.
- clippy's `unnecessary_lazy_evaluations` now counts float arithmetic and struct
  literals as cheap (`then(|| a / b)` becomes `then_some(a / b)`, twelve sites), and
  `items_after_test_module` fires on four inline `mod tests` with code below them. All
  fixed in place, no `allow`.
- Two mod guests, `checkpoint_circuit.wasm` and `slipstream.wasm`, come out different and
  are committed anew (`just rebuild-guests`).

## What a console build leaves out

The PSP and 3DS programs take their size out of a race's memory, so a build for
`target_os = "psp"` or `"horizon"` does not link what it can never use. Measured on
the race programs of 2026-12-27 by searching their `.rodata` for each file's content:

| Left out | Bytes in each program | Switch |
| --- | ---: | --- |
| the five titles' recorded render pipelines (`race_pipelines.tsv`, a wgpu list) | 420,000 | `oag_title::recorded_pipelines` |
| the HD and 2048 disc translations (PortugueseBR, German) | 362,000 | `oag_ui::strings` |

The desktop, web, Android and Vita builds are unchanged.

The 3DS also builds `std` without its `backtrace` feature
(`-Z build-std-features=panic-unwind`), which drops the symboliser (gimli, addr2line):
152,000 bytes of code; a panic message keeps its file and line. The PSP's `std` links
no symboliser, and the same flag made its program 177,000 bytes larger, so it keeps
the default.

The PSP program aborts on a panic (`panic = "abort"`), as the 3DS one does: no unwind
tables and no landing pads, 1,948,000 bytes off the `EBOOT.PBP`. An abort on the PSP is a
CPU trap, so the panic hook writes `panic.txt` beside the program and then leaves to the
system menu the way HOME does, from whichever thread panicked. Checked in PPSSPP with a
deliberate panic on the main, sound, music decode, music output, records and report
threads; without the exit the same build stops on a memory fault.

Functions that run once in a race (`Race::start`, `read_sim`, `load_hud`,
`load_race_sounds`, the world hash) are marked `optimize(size)` on the two console
targets only, never anything a race step, a picture or the mixer runs: 212,000 bytes off
the PSP's `EBOOT.PBP`, 51,000 off `race.3dsx`, load and frame times unchanged in PPSSPP.

## release.yml

Triggered by a pushed tag `v*` or a manual run. A manual run uploads workflow
artifacts only. The `release` job runs for a tag only and creates a **draft**
GitHub Release; the maintainer publishes it by hand.

`nightly.yml` calls this workflow once a day with `nightly: true` and publishes a
rolling pre-release; see [packaging.md](packaging.md#nightly-builds).

### Artifacts

Names are stable: `OpenAntiGrav-<version>-<platform>.<ext>`, where `<version>` is
the tag without its `v` (a manual run uses `dev-<sha7>`). A consumer (an AUR
`-bin` PKGBUILD, the website's download links) builds its download URL from these.
An AppImage's name leaves out "linux", which the AppImage catalog warns about, and
spells the architecture as `appimagetool` does; in 0.5.0 the names were `linux-x86_64.AppImage` and
`linux-arm64.AppImage`.

| File | Contents | For |
| --- | --- | --- |
| `OpenAntiGrav-<v>-x86_64.AppImage` | `oag-game`, baseline x86-64, built in Debian bookworm (glibc 2.36); both licences and `licences/` in `usr/share/licenses/openantigrav/` (every AppImage) | any 64-bit Linux PC |
| `OpenAntiGrav-<v>-linux-x86_64.tar.gz` | the same binary, both licences, `licences/`, [`README.txt`](#the-player-readme), desktop entry, icon | distribution packages, machines without FUSE |
| `OpenAntiGrav-<v>-steamdeck-x86_64.AppImage` | `oag-game` compiled for Zen 2 (`-C target-cpu=znver2`) | Steam Deck; refuses to start on a CPU without AVX2/FMA/BMI2 |
| `OpenAntiGrav-<v>-aarch64.AppImage`, `OpenAntiGrav-<v>-linux-arm64.tar.gz` | the same two files for AArch64, built on GitHub's arm64 runner | 64-bit ARM Linux with a Vulkan driver; in the nightly and in every tagged release after `v0.5.0-rc.1`; never run on an ARM machine |
| `OpenAntiGrav-<v>-windows-x86_64.zip` | `oag-game.exe`, both licences, `licences/`, [`README.txt`](#the-player-readme) | Windows 10+ x64 (MSVC target, [cross-built](#the-windows-build)) |
| `OpenAntiGrav-<v>-android-arm64.apk` | `oag-game` as a NativeActivity cdylib, stripped, debug-signed, no game content; both licences and `licences/` in `assets/` | arm64 phones, Android 8+ with a Vulkan driver ([android.md](android.md)) |
| `OpenAntiGrav-<v>-macos-arm64.zip` | `OpenAntiGrav.app` (ad-hoc signed, not notarized), both licences, `licences/` | Apple Silicon Macs, macOS 11+ ([macos.md](macos.md)); never run on a Mac |
| `OpenAntiGrav-<v>-ios-arm64.ipa` | `OpenAntiGrav.app` for iPhone and iPad, ad-hoc signed only, no game content | **not published**: the `ios` job's artifact only; the player re-signs it ([ios.md](ios.md)); never run on a device |
| `OpenAntiGrav-<v>-3ds.zip` | `3ds/OpenAntiGrav/` with `OpenAntiGrav.3dsx`, both licences and `LICENCES.txt`; no game content | New 3DS family with the Homebrew Launcher ([below](#the-3ds-archive)) |
| `oag-server-<v>-linux-x86_64.tar.gz` | static (musl) `oag-server`, the official mods, both licences, `licences/`, a README | self-hosters ([self-hosting.md](../networking/self-hosting.md)); not a game download |
| `SHA256SUMS` | checksums of every file of the release | verification, AUR `sha256sums` |

Only `oag-game` and, for self-hosters, `oag-server` ship. `oag-unpack`, `oag-wad`, `oag-trace`, `oag-view` and
`oag-psarc-diff` are reverse-engineering tools for contributors, run from a
checkout; a player never needs them.

The Steam Deck build is the existing `just appimage-deck` recipe
(`scripts/build-appimage.sh --container --target-cpu znver2`), not a second
packaging path. Its glibc floor is already settled by
[packaging.md](packaging.md#glibc): a Deck on any SteamOS 3.5 or later branch
clears it, so no Steam Linux Runtime container is needed. Gamepad and button-glyph
detection under Steam Input is the engine's own (`crates/input/src/prompt.rs`),
nothing in the package.

**Adding an artifact later.** Another job that uploads into the same
`dist/`-style artifact name pattern and is added to the `release` job's `needs:`
and its name to the download pattern is enough: `release` checksums every file it
downloaded. The `android` job is the worked example: it runs `scripts/build-apk.sh`.

### Zero game content

Every artifact is unpacked in the job (`--appimage-extract`, `tar -x`, `7z x`)
and run through `python3 scripts/check-leakage.py --dir <unpacked>`, the same
extension list `just audit-leakage` applies to the git tree, so the repository and
the packages are held to one definition. `scripts/build-appimage.sh` calls the
same mode on its AppDir (it used to keep a shorter hand-copied list that lacked
`psarc` among others). The allowances, each by path or by provenance rather than by extension:

- the generated window and launcher icons (`oag-game.png` and the Android and iOS sizes);
- a screenshot a packaged mod's `README.md` names, beside its `oag-mod.toml`;
- a `.png` inside a mod folder whose source `src/<stem>.svg` sits beside it: the mod's own
  vector art, rendered (official-mods' `slipstream/icons/`).

### Tags and versions

One `workspace.package.version` covers every crate. The `version` job runs
`scripts/release-version.py`, and every other job needs it, so a bad tag fails
before anything is built.

| Tag, with workspace version 0.5.0 | Artifacts named | Binaries report | GitHub Release |
| --- | --- | --- | --- |
| `v0.5.0` | `0.5.0` | `0.5.0 (<sha7>)` | draft |
| `v0.5.0-rc.1` | `0.5.0-rc.1` | `0.5.0-rc.1 (<sha7>)` | draft, pre-release |
| `v0.5.1`, `v1`, `v0.5.0-beta.1` | none: the run fails with a sentence | | none |

A candidate does not change `Cargo.toml`: the workspace holds the version being
released, and the tag's `-rc.N` becomes the build's version suffix
(`OAG_VERSION_SUFFIX`), as `-nightly` does. 0.5.x fixes are tagged on a branch
`release/0.5`, with the workspace version bumped there first. The check is
`just check-release-tag`.

A tag also sets `OAG_RELEASE`, which makes `oag_net::RELEASE_VERSION` the version instead of empty:
the launcher then shows `0.5.0`, or `<sha7>` while the pointer is on it, where a nightly or a local
build shows its commit and date.

The job also hands every build one `OAG_GIT_HASH` (the commit's first seven
characters) and that suffix, so a release's game and server report the same
`oag_net::BUILD_VERSION` on every platform. A set `OAG_GIT_HASH` leaves
`oag_net::SUBMODULE_PINS` empty, which only matters to a run from a checkout.

### The player README

The Windows zip and the Linux tar.gz carry `packaging/release/README.txt` as `README.txt` beside
the program: what it is, how to start, where game files and settings go, the install guide's link.
The zip's copy has CRLF line ends. The AppImage, macOS, Android and server artifacts do not carry
it. It names per-user folders that `oag_source` searches, so a folder change updates it.

### The server archive

The `server` job runs `scripts/package-server.sh <version> dist`, which builds a
static musl binary with `scripts/build-server-portable.sh musl` and stages
`mods/`, the licences and `packaging/server/README.md` under one top directory.
musl's notice, which the static binary owes, is copied from zig into `licences/`.
`ring`'s C is compiled by zig, downloaded at a pinned version and checksum. The
job checks `ldd`, the build string and `check-leakage.py --dir`. A manual run
builds it too; a nightly does not.

To build it locally (Rust target `x86_64-unknown-linux-musl`, zig on `PATH`):
`scripts/package-server.sh 0.5.0 target/dist-server`.

A tagged release writes no `downloads.json`: only nightly's publish job does,
and it lists game downloads alone.

### The 3DS archive

The `n3ds` job runs `scripts/package-n3ds.sh <version> dist`: `ports/n3ds/build.sh --bin race`
without the `test-words` feature, so a player's build, with build paths trimmed
(`-Z trim-paths`, still unstable on that nightly) and wrapped with a title and icon for the
Homebrew Launcher. The zip unpacks onto the top folder of the memory card. The game data is not
in it: the player converts their own disc ([web-converter.md](web-converter.md)).

devkitARM comes out of the `devkitpro/devkitarm` container image, pinned by digest in the job.
Its programs need glibc 2.36 at most, so they run on the runner itself. The Rust nightly is the
one `ports/n3ds/build.sh` names. On a nightly the job is `continue-on-error`; a tagged release
needs it.

To build it locally: `DEVKITPRO=... scripts/package-n3ds.sh dev target/dist-3ds`.

### Build paths in the binaries

`release.yml` sets `CARGO_PROFILE_DIST_TRIM_PATHS=object` for every job, so a
panic message and a backtrace name `crates/...` files, not the build machine's
directories (measured on the Linux build with Rust 1.101: 232 strings with a home
directory without it, none with it; backtraces keep file and line).
`scripts/build-appimage.sh` hands the variable into its container. It is not in
`Cargo.toml` because Rust 1.100, the project's minimum, does not know the key. A
local build through a compiler cache that rewrites paths itself (`kache`) shows
nothing about this: build with `RUSTC_WRAPPER=` and `CARGO_BUILD_RUSTC_WRAPPER=`
empty to check it.

### The Windows build

The `windows` job runs on `ubuntu-24.04` and cross-builds the MSVC target with
[cargo-xwin](https://github.com/rust-cross/cargo-xwin) (`clang-cl`, `lld-link`,
`llvm-lib`), because `oag-avcodec` builds FFmpeg's `libavcodec` with a POSIX
`configure` and `make`. `cargo-xwin` downloads Microsoft's C runtime and Windows
SDK; its README says using it accepts
[Microsoft's license](https://go.microsoft.com/fwlink/?LinkId=2086102). There is no flag
to set: the pinned 0.24.2 calls the `xwin` library (`src/compiler/clang_cl.rs`), not the
`xwin` command that has `--accept-license`. Three things the job sets:

- `clang-19`, `clang-tools-19` (`clang-cl`), `lld-19` and `llvm-19`, with
  `/usr/lib/llvm-19/bin` on `PATH`:
  the downloaded CRT refuses a clang older than 19 (`STL1000`), Ubuntu 24.04's
  default is 18, and that `bin` is where `clang-cl`, `lld-link`, `llvm-lib` and
  `llvm-nm` are found by name;
- `CXXFLAGS=-msse4.1 -mpopcnt`, for `ctt-astcenc`, which passes no such switch
  for an MSVC target (`cl.exe` needs none). It applies to every C++ file, so that
  crate's SSE2 variant may also use SSE4.1. It is only reached by the opt-in ASTC
  re-encode, offered on GPUs that sample no BC.
- `CARGO_PROFILE_DIST_DEBUG=0`: the zip ships `oag-game.exe` alone, no `.pdb`,
  so the `dist` profile's `debug = 1` reaches no player. With it, the fat-LTO,
  one-codegen-unit link peaked at 17.1 GB resident (measured 2026-12-08 with
  `/usr/bin/time -v` on the `cargo xwin` build, at `22ec4c239` and `c43021d17`
  alike), over the hosted runner's 16 GB: the 2026-12-08 nightly sat 57 minutes
  in the build and died with "The hosted runner lost communication with the
  server". Without debug info the same build peaked at 4.4 GB.

Checked locally 2026-11-29: the job's commands in a bare `ubuntu:24.04`
container with the `dist` profile, and the resulting exe under Wine. Never run
on GitHub.

### Cutting a release

1. Merge to `main` and wait for `ci.yml` to be green.
2. Set `version` in `Cargo.toml`'s `[workspace.package]` if it should change.
3. `git tag v0.2.0 && git push origin v0.2.0` (or `v0.2.0-rc.1` for a
   candidate, [above](#tags-and-versions)).
4. Watch the `Release` run. It ends with a draft release holding the seven game
   downloads, the Deck AppImage, the server archive and `SHA256SUMS`. A failed
   build of any of them, arm64 Linux included, stops the draft.
5. Read the draft and edit the notes. Name every outside contributor whose pull
   request is in the release, with the pull request and their GitHub tag, for
   example "Shields in Omega's Time Trial recover at each circuit's own rate
   (#49, thanks to `@name`)". In the notes the tag is written without
   backticks, so GitHub links and notifies them. Bots are not named. The merged
   pull requests since the last release:
   `gh pr list --state merged --search "merged:>=<last release date>" --json number,title,author`.
   A fix cherry-picked to a release branch counts for that release.
6. Publish.

To try the build without a tag: Actions tab, `Release`, "Run workflow" on a
branch. Download the artifacts from the run page.

### What was verified, and what was not

The tag check and the server archive, 2026-12-17, with `act` against a local
clone: the `version` job passed `v<workspace>` and `-rc.1` (pre-release) and
failed a mismatched tag and `v1`; the `server` job built the archive and passed
its `ldd`, build-string and leakage steps. Its `upload-artifact` step fails under
`act`, whose artifact server rejects the v7 request. A container AppImage build
and the server archive, given the same `OAG_GIT_HASH` and suffix, report the
same build string. The `release` job has not run.

Local only (see the lane report for the logs): the same `cargo` and
`build-appimage.sh` commands the workflow uses, in a clean Ubuntu 24.04 container
for the `ci.yml` steps, and a MinGW cross-build of `oag-game` for Windows. A
cross-build proves the code compiles for Windows; it does not prove the
GitHub-hosted steps (`upload-artifact`, `gh release create`), which only a real
run exercises. The MSVC target is covered [above](#the-windows-build). The
container had no Vulkan driver, so GPU tests skipped there. `act`
is not installed on the development machine.

### Runner images and action runtimes

Checked 2026-10-10, ahead of two GitHub changes due 2026-10-19 (Node 20 actions
forced onto Node 24; `ubuntu-latest` moving to Ubuntu 26.04).

- **Linux jobs pin `ubuntu-24.04`** in all four workflows. The shipped AppImage
  does not depend on the runner's glibc: it is built inside Debian bookworm
  (`--container`) and references glibc 2.35 symbols at most, see
  [packaging.md](packaging.md#glibc). The jobs that do lean on the image are
  the `apt-get` lines, the Android SDK path (`sdkmanager "ndk;27.3.13750724"`)
  and the host `strip` of the tarball binary, none of which were checked on
  26.04. Moving a pin to 26.04 is a deliberate change, made after a trial run.
- **Actions** moved to their Node 24 majors: `actions/checkout` v4 -> v7,
  `actions/setup-python` v5 -> v7, `actions/upload-artifact` v4 -> v7,
  `actions/download-artifact` v4 -> v8, `cloudflare/wrangler-action` v3 -> v4.
  `Swatinem/rust-cache@v2` already runs on node24; `dtolnay/rust-toolchain` and
  `taiki-e/install-action` are composite actions (no Node).
- **Behaviour that matters here.** download-artifact v8 still takes `pattern`
  and `merge-multiple` (the nightly publish filter); its v5 change only affects
  download by artifact ID, which nothing uses. v8 errors on a digest mismatch
  and unzips by Content-Type, neither a concern for our zip artifacts.
  upload-artifact keeps `include-hidden-files` (pages.yml sets it).
  checkout v7 blocks fork PR checkouts under `pull_request_target` and
  `workflow_run`, which no workflow uses. wrangler-action v4 installs Wrangler 4
  by default; the one command (`pages deploy`) exists in both.
  Only `actionlint` and `act --list` have run; nothing ran on GitHub.
