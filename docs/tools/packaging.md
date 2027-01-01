# Packaging: the AppImage, and the Steam Deck

`just appimage` produces one file, `data/appimage/OpenAntiGrav-x86_64.AppImage`,
that runs the engine on any x86_64 Linux with a Vulkan driver - a Steam Deck
included. It contains the engine and nothing else: **no game content is ever
packaged** (see [legal](../overview/legal.md)), so the player supplies their own
disc image and the game looks for it beside the AppImage.

"A Vulkan driver" need not be a hardware one: a machine with Mesa's lavapipe
installed (`vulkan-swrast` on Arch, `mesa-vulkan-drivers` on Debian) presents a
CPU adapter that the OPTIONS -> GRAPHICS -> RENDERER row offers like any other,
marked `(cpu)`. That is a diagnostic path rather than a way to play - pair it
with RENDER SCALE 50 - but it is the difference between the AppImage starting and
not on a machine with no working GPU driver. See
[menus](../architecture/menus.md).

```sh
just appimage                       # dist-profile build, then pack
just appimage-portable              # the same, built against an older glibc
just appimage-deck                  # portable, compiled for the Steam Deck's CPU
just appimage --skip-build          # pack whatever is in target/dist
just appimage --out /tmp/oag.AppImage
```

**For a Steam Deck, use `just appimage-deck`.** A native build links against
whatever glibc this machine has, and refuses to start on anything older; the
portable one is built in a container and loads on glibc 2.34 or newer, and the
Deck's is that same container build compiled for the Deck's Zen 2 core
(`-C target-cpu=znver2`, see [A CPU-tier build](#a-cpu-tier-build)), written as
`OpenAntiGrav-x86_64-steamdeck.AppImage`. `just appimage-portable` stays the
baseline x86-64 build, for an older Linux machine that may not have AVX2. That is
[the glibc floor](#glibc), the one real portability constraint here, and the only
reason there are two recipes rather than one.

[Releases and CI](releases.md) is what builds these in GitHub Actions and names the downloads.

The work happens in [`scripts/build-appimage.sh`](../../scripts/build-appimage.sh),
which assembles an AppDir from [`packaging/appimage/`](../../packaging/appimage/)
and hands it to `appimagetool`. `appimagetool` is downloaded into `data/tools/`
on first use, next to the Ghidra extensions - gitignored, like everything else
under `data/`. Nothing binary is committed: even the icon is generated, by the
freshly built binary's own `--write-icon`, which rasterises
[`assets/icons/64x64.svg`](../../assets/icons/64x64.svg) through `oag_game::icon`
- the same code path `app/window.rs` uses for the live window/taskbar icon, so
the two can never draw two different pictures.

## The dist profile

Shipped builds use `[profile.dist]` in `Cargo.toml`, which inherits `release`
and adds `lto = "fat"` and `codegen-units = 1` (`debug = 1` kept as `release`
has it). `release.yml` (the Linux container build, the tarball and the Windows
zip), `scripts/build-appimage.sh` and `scripts/build-apk.sh` build with
`--profile dist` and read the binary from `target/dist/` (the APK's
`.so` from `target/<triple>/dist/examples/`). Every local
`cargo run --release` recipe keeps the quick `release` profile, and
`just build-dist` is a local dist build. `just build-cpu` stays `release`.
Binary size is not a concern; load time and runtime speed are.

### The `dev-cli` feature

`--seed` and `--give` choose the world generator's seed and hand the player a weapon, so a
shipped binary does not have them: they exist behind `oag-game`'s `dev-cli` feature, which is
a default feature. Every packaging build (`release.yml`, `scripts/build-appimage.sh`,
`just build-dist`, `just build-cpu`, `just mac-app`, `just ios-app`, `scripts/build-apk.sh`, the
web build) passes `--no-default-features --features extensions` (or `android,extensions`) and
so builds without it; clap then rejects both flags as unknown arguments, and with them
`--force-rocket-hit-velocity` and `--force-rocket-hit-at`, comparison aids gated the same way
([particle-fill.md](../rendering/particle-fill.md#the-volley-posed-at-its-two-points)), and
`--hash-at-tick` ([oag-game.md](oag-game.md#proving-the-window-by-hash)).
The same feature offers the FRONT END STYLE row on Wipeout Omega Collection: the Fury style it
ships and never picks ([fe-style-colours.md](../ghidra/functions/ps4-omega-eu/fe-style-colours.md#the-fury-art-that-ships-unused)).
A perf-test APK that
`scripts/android-race-phases.sh` drives (it passes `--seed 1`) is built with
`OAG_APK_DEV_CLI=1 just apk`. `--pose` and the other capture flags stay in every build. A race
run with `--seed`, `--give` or `--pose` is unofficial (`oag_game::official::unofficial`): it
saves no record, medal, loyalty award or ghost.

Measured 2026-10-09, AMD Ryzen 9 7900 (12 cores, 24 threads), Linux, rustc 1.99,
`RUSTC_WRAPPER` unset (sccache would hide build times), the EU Pulse CHD and
the EU HD/Fury ISO, `oag-game <image> --race --no-audio --screenshot out.png
--hold cross --ticks N`, 9 interleaved rounds, medians (min-max). Machine load
average (1 minute) was 3.3-6.0 during the runs, the maintainer's own session
and other lanes included; the build times were taken at load 2 (release),
27 falling to 8 (dist) and 6.5-9 (CPU tiers), so read them as indicative.

| | release | dist | dist + x86-64-v2 | dist + x86-64-v3 |
| --- | --- | --- | --- | --- |
| Pulse load to first frame (`--ticks 0`), s | 0.879 (0.862-0.896) | 0.862 (0.849-0.870) | 0.858 (0.841-0.881) | 0.847 (0.840-1.141) |
| HD load to first frame (`--ticks 0`), s | 1.815 (1.801-1.838) | 1.782 (1.759-1.816) | 1.809 (1.781-1.829) | 1.790 (1.770-2.280) |
| Pulse 100,000 sim ticks, s | 3.395 (3.353-3.446) | 2.842 (2.813-2.912) | 2.924 (2.896-3.398) | 2.753 (2.727-3.928) |
| Sim cost per tick (that minus load, / 100,000), us | 25.2 | 19.8 | 20.7 | 19.1 |
| Clean build of `oag-game` | 1 m 02 s | 2 m 19 s | 2 m 22 s | 2 m 38 s |
| Binary size | 231 MB | 147 MB | n/a | n/a |

What it says. The sim loop is the clear win: 21% fewer microseconds a tick
(race + physics + AI, no rendering). Load time barely moves (2% Pulse, 2% HD),
because it is disc decoding, shader compilation and GPU setup, most of it
outside code LTO touches. The dist binary is also 36% smaller, which was not
the aim. Here a clean dist build costs about 2.2x the wall time of a release one; a CI runner has fewer cores than this machine and will pay more (not measured). `x86-64-v2` is within noise of
plain dist. `x86-64-v3` is 3.5% faster again on the sim loop and 1-2% on
load, which is too small to give up the CPUs it would drop (anything before
Haswell/Excavator and Zen 1: no AVX2/FMA/BMI2, including every Intel
Pentium/Celeron before 2020-ish and some VMs that mask AVX), so it is not wired.
The Deck AppImage keeps its `znver2` build, now with the dist profile too.

Not isolated: the CPU cost of a rendered frame. `--screenshot` renders one
frame at the end, so it sits inside the load figure, and the frame meter
(`oag_present::Meter`) only runs in a windowed game. A windowed comparison
needs a GPU on a display; this was left to the maintainer.

Determinism: `cargo test --profile dist -p oag-core --test determinism` (2
passed) and `-p oag-physics --test determinism` (5 passed) match the committed
reference hashes, both on the plain dist profile and with
`RUSTFLAGS="-C target-cpu=x86-64-v3"`. `just check-determinism` is a source
scan and does not depend on the profile (OK, 351 files). LTO and codegen units do not license float reassociation, and the hashes agree.

## A CPU-tier build

`just build-cpu [cpu]` builds a release `oag-game` with `-C target-cpu=<cpu>`
into `target/cpu-<cpu>/`, leaving the baseline build alone. The default,
`x86-64-v3`, assumes AVX2, FMA and BMI2 - every Intel since Haswell and every
Zen - and so every Steam Deck; `znver2` is the Deck's own core and adds only
its scheduling model. `just appimage-deck` ships the `znver2` one, through
`scripts/build-appimage.sh --target-cpu`; `just appimage` and
`just appimage-portable` stay baseline, which starts on anything, where a tier
binary refuses to start on a CPU without the instructions. (Checked on the
Deck AppImage's binary: 128,224 instructions touch a `ymm` register against
1,223 in the baseline build, and BMI2's `shlx`/`sarx`/`shrx` appear 3,392 times
against 13.)

Measured 2026-10-03 on a Ryzen 9 7900, against the baseline build of the same
commit:

| | baseline | `x86-64-v3` | `znver2` |
| --- | --- | --- | --- |
| `Scene::render` CPU, Pulse, rocket volley (`OAG_RENDER_BENCH`), median of three | 604 us | 585 us | 566 us |
| load plus 900 ticks, HD | 2.96 s | 2.97 s | - |

**The simulation is unaffected, and that was checked rather than assumed.**
Rust never contracts `a * b + c` into a fused multiply-add on its own and
never reassociates float arithmetic, so the instructions a tier adds change
how wide integer and copy loops run, not what a float sum comes to. All four
determinism suites (`oag-core`, `oag-physics`, `oag-gameplay`, `oag-ai`) pass
under both tiers against the committed references, and ten race captures
across Pulse PSP, Pulse PS2 and HD are byte-identical to the baseline build's.
A future `mul_add` or algebraic float op in a gameplay crate would break that,
which [determinism](../architecture/determinism.md) already forbids there.

The gain is small because the CPU is rarely the limit: on an integrated GPU
the frame is GPU-bound twenty times over.

## A fast local build

`just deploy deck --fast` (or `scripts/build-appimage.sh --container --fast`) is
for the edit-deploy loop to a Steam Deck, never for a release or a performance
measurement. It builds the same `dist` profile with cargo's per-profile
environment overrides instead of a change to `Cargo.toml`: thin LTO, 16 codegen
units, incremental, no debug info (the AppImage strips it anyway), linked with
mold. The container build gets mold from a second image,
`packaging/appimage/Containerfile.fast` (`oag-appimage-build:bookworm-mold`,
layered on the release image), so the glibc floor is unchanged and the release
image never carries it.

It keeps its own target directory (`data/appimage/container/target-fast`) and
writes `OpenAntiGrav-x86_64-portable-fast.AppImage`, which lands on the Deck's
Desktop beside the release one rather than over it. `release.yml`, `just
appimage-portable`, `just appimage-deck` and a plain `just deploy deck` are
untouched: they still build fat LTO with one codegen unit and link with GNU ld.

Why the profile and not only the linker: in `dist` the time goes to whole-program
LTO, which rustc runs on one core before the linker starts, so mold alone shortens
only the last step.

Measured 2026-11-24 on om (Ryzen 9, 24 threads) at load 30 to 37, each build of
`oag-game` in the container, AppImage assembly included, one-line change in
`crates/game/src/app/session/frame.rs` for the warm rows:

| | default (`dist`, GNU ld) | `--fast` (thin LTO, mold) |
| --- | --- | --- |
| cold, empty target directory | 494 s | 108 s |
| warm, one-line change | 381 s | 45 s |

The `--fast` binary's `.comment` names `mold 1.10.1`, and its glibc floor is the
same 2.35.

## Why AppImage, and not Flatpak

Decided 2026-07. **AppImage now, Flatpak later if the project ever wants to be
installed rather than tried.**

The Deck's SteamOS has an immutable root filesystem: `pacman` is off the table
without unlocking it, and anything installed that way is wiped by the next OS
update. Both AppImage and Flatpak survive that. What separates them is the
feedback cycle, which at this stage of the project is the whole point:

| | AppImage | Flatpak |
| --- | --- | --- |
| Getting a new build onto the Deck | copy one file | build, sign, serve or `flatpak-builder` on the device |
| Prerequisites on the Deck | none | a runtime (`org.freedesktop.Platform`) per SDK version |
| Iterating twenty times an afternoon | copy, run | rebuild the bundle each time |
| Uninstalling | delete the file | `flatpak uninstall` |
| Store-friendly, sandboxed, updatable | no | yes |

The last row is the whole case for Flatpak, and it is a case about
*distribution*, which this project is nowhere near. Until then, a single
executable file that needs nothing installed wins.

What would flip the decision: wanting sandboxing, wanting Flathub, or wanting
delta updates. None of that changes anything in the engine - the AppDir already
separates the binary from its launcher - so it stays a packaging decision rather
than an architectural one, and no ADR is warranted yet.

## What is bundled

Nine small client libraries, and only as a fallback for a host that lacks them
([below](#without-the-client-libraries)). Everything else comes from the host. That is not laziness; it is the AppImage convention
followed deliberately, and it is possible because the engine's dependency surface is
almost entirely static Rust:

```
$ ldd target/release/oag-game
    linux-vdso.so.1
    libudev.so.1 => /usr/lib/libudev.so.1
    libpipewire-0.3.so.0 => /usr/lib/libpipewire-0.3.so.0
    libasound.so.2 => /usr/lib/libasound.so.2
    libgcc_s.so.1 => /usr/lib/libgcc_s.so.1
    libm.so.6 => /usr/lib/libm.so.6
    libc.so.6 => /usr/lib/libc.so.6
```

- **`libc`, `libm`, `libgcc_s`** are the base system. Bundling a C library and
  then loading the host's driver stack against it is the classic way to break an
  AppImage.
- **`libudev.so.1`** is the host's own device manager, which is what
  `gilrs` reads gamepads through. It talks to the running `systemd-udevd` and
  must be the host's copy; SteamOS has it, as does every distribution that boots
  with systemd. It is on the AppImage excludelist for exactly this reason.
- **`libasound.so.2`** is what `cpal` (`oag-audio`'s output device) plays sound
  through. Host-owned for the same reason as `libudev`: it is where
  PulseAudio/PipeWire's own ALSA plugin lives, so a bundled copy would bypass
  whatever the host's audio server actually routes through, and it is on the
  AppImage excludelist alongside it. Needs `libasound2-dev` at *build* time
  only, for its headers and `alsa.pc` - `packaging/appimage/Containerfile`
  installs it for the `--container` build the same way it installs
  `libudev-dev`.
- **`libpipewire-0.3.so.0`** is the PipeWire client library `cpal`'s PipeWire
  host talks to the running daemon through (see `crates/audio/Cargo.toml` for
  why that host is enabled). Host-owned for the same reason again: the client
  library should match the daemon it connects to. Unlike the two above, **this
  one is a hard link-time dependency rather than a `dlopen`**: the fallback to
  PulseAudio and ALSA happens inside `cpal` at *device* selection, well after
  the loader has already needed the library. So the package carries a copy in
  `usr/lib/fallback/pipewire`, and `AppRun` puts that folder on the loader's path
  only when the host has none ([below](#without-the-client-libraries)). The bare
  program from the `.tar.gz` or a source build has no such copy and does not
  start without the library. SteamOS has PipeWire, as does every
  current desktop distribution. Build time needs `libpipewire-0.3-dev`, and -
  uniquely in this workspace - `libclang-dev` too, because `libspa-sys`
  generates its bindings with bindgen. Bookworm's PipeWire is 0.3.65 against
  the `0.3` the sys crates ask for, so the container's frozen version is new
  enough.
- **Vulkan and the windowing libraries are not linked at all.** `wgpu` loads
  `libvulkan.so.1` and `winit` loads `libwayland-client`/`libX11` with `dlopen`
  at runtime, so they come from the host - which is required, not merely
  convenient: the Vulkan loader has to find the host's ICD (RADV on the Deck)
  and a bundled loader would not.
- **FFmpeg's `libavcodec` is linked** into the Linux binary for ATRAC3+, Bink
  audio and every movie picture ([ADR-0101](../architecture/adr/0101-libavcodec-decodes-every-disc-codec-in-process.md),
  LICENCES screen). The container builds it from its pinned tarball with `make`
  and NASM.
- **No package needs or fetches the `ffmpeg` executable**
  ([ADR-0106](../architecture/adr/0106-no-build-needs-the-ffmpeg-executable.md)).

The AppImage runtime itself is statically linked - `ldd` on the produced file
reports "not a dynamic executable" - so **`libfuse2` is not needed**, which used
to be the standard reason an AppImage would not start on SteamOS. It does need
`/dev/fuse`, which SteamOS provides. If a machine ever refuses to mount it,
`APPIMAGE_EXTRACT_AND_RUN=1 ./OpenAntiGrav-x86_64.AppImage` unpacks to a
temporary directory instead and needs no FUSE at all.

**On a Deck running the 64-bit Steam client (`steamrt64`), that variable is
required for a non-Steam shortcut.** The older 32-bit client (`ubuntu12_32`)
started a shortcut on the host. `steamrt64` starts it inside the Steam Runtime
container (`steam-runtime-launch-client --alongside-steam` in
`~/.local/share/Steam/logs/console_log.txt`), where the AppImage cannot mount
itself. It exits before `oag-game` writes a single log line. The only trace is
`Cannot mount AppImage, please check your FUSE setup.` in `journalctl --user`.
The same file still mounts from an ssh or Desktop Mode terminal. The fix is the
shortcut's launch options (Properties, Launch Options):

```
APPIMAGE_EXTRACT_AND_RUN=1 %command%
```

The chooser can write this shortcut for you, per title, with the option included: [steam.md](steam.md).

### Without the client libraries

The program needs a few libraries that a small Linux system may lack. The package
carries them in `usr/lib/fallback`, one folder a set:

| Set | Libraries | Who needs it |
| --- | --- | --- |
| `pipewire` | `libpipewire-0.3.so.0` | the program itself, before it starts |
| `xkb` | `libxkbcommon.so.0`, `libxkbcommon-x11.so.0`, `libxcb-xkb.so.1` | `winit`'s keyboard, opened at runtime |
| `x11` | `libXcursor.so.1`, `libXi.so.6`, `libXrender.so.1`, `libXfixes.so.3`, `libXext.so.6` | `winit`'s X11 window, opened at runtime |

`AppRun` asks the loader for each set by preloading it into a shell that does nothing.
Only a set the host has not whole goes on the loader's path, and then the whole set, so
that two copies of different age never meet. Vulkan, `libX11`, `libxcb`, the Wayland
client, `libudev` and ALSA stay the host's: they belong to its driver, display or
devices. `scripts/build-appimage.sh` takes the copies from the image the program is
built in, so they ask for no newer glibc than it does (2.34 in Debian bookworm's).

The 0.5.0 AppImage did not start on the AppImage catalog's test machine
([AppImage/appimage.github.io#14419](https://github.com/AppImage/appimage.github.io/pull/14419)),
Ubuntu 22.04 without PipeWire and `libxkbcommon-x11`. Checked on 2026-12-26 in an
`ubuntu:22.04` container with that machine's own package list, no network, a virtual X
display and Mesa's CPU Vulkan driver:

| Package | Result |
| --- | --- |
| 0.5.0 as released | exits at once, status 127: `error while loading shared libraries: libpipewire-0.3.so.0` |
| with the `pipewire` set only | panics on its first window: `Library libxkbcommon-x11.so could not be loaded` |
| with all three sets | shows its window, also inside `firejail --net=none` as the catalog starts it |
| the same, and `libxkbcommon`, `libXcursor`, `libXi` or `libXrender` removed as well | shows its window |

With no sound card the game runs silent, with an ALSA device it plays through ALSA.

The three AppImages of the 0.5.0 release were replaced with repacked ones: the same
program, byte for byte, plus the sets, `AppRun` and the two licences, with new lines in
`SHA256SUMS`. The x86-64 and Steam Deck files were started in that container; the arm64
one was only compared. A machine that has the libraries keeps using its own.

## <a id="glibc"></a>The glibc floor

**The one real portability constraint.** A dynamically linked binary records the
symbol *versions* it was linked against, and the linker always binds to the
newest the build host offers. Building on Arch with glibc 2.44 produced
references to `GLIBC_2.44` (`cosh`, `sinh`) and `GLIBC_2.43` (`acosf`, `asinf`,
`atan2f`, ...) - all libm, none of them anything the code asks for by name. On a
machine with an older glibc the loader refuses the binary outright:

```
./OpenAntiGrav-x86_64.AppImage: /usr/lib/libm.so.6: version `GLIBC_2.44' not found
```

`just appimage` therefore prints the floor it produced, computed from the binary
itself, and says so loudly when it is above the portable baseline:

```sh
objdump -T target/release/oag-game | grep -o 'GLIBC_[0-9.]*' | sort -uV | tail -1
```

Check the target's, on the Deck itself, and compare:

```sh
ldd --version | head -1
```

### The fix: build against an older glibc

`just appimage-portable` does exactly that, and it is **verified, not
suggested**: `scripts/build-appimage.sh --container` builds the release binary
inside Debian bookworm - glibc 2.36 - from
[`packaging/appimage/Containerfile`](../../packaging/appimage/Containerfile),
then packages it the same way. The AppImage convention is to build on the oldest
base you intend to support, and this is that.

```sh
just appimage-portable              # podman or docker; the image is built once
CONTAINER_ENGINE=docker just appimage-portable
```

Measured on 2026-07, building the same commit both ways:

| Build | Newest GLIBC symbol referenced | Runs on |
| --- | --- | --- |
| native (Arch, glibc 2.44) | `GLIBC_2.44` | glibc 2.44 or newer only |
| `--container` (bookworm, glibc 2.36) | **`GLIBC_2.34`** | glibc 2.34 or newer |

2.34, not 2.36: bookworm's libm does not *have* the newer symbol versions, so the
linker binds to the oldest ones that satisfy each reference, and 2.34 is where
glibc last versioned the maths functions this code reaches. glibc 2.34 is
August 2021, which is older than the Steam Deck itself.

How that was checked, because a different glibc can mean a different *libm
implementation* and every symbol that forced the 2.44 floor was a transcendental
(`cosh`, `sinh`, `acosf`, `asinf`, `atan2f`) - which the simulation does reach:

- the floor itself, by both `objdump -T` and `readelf -V` on the produced binary;
- **the determinism test, run inside the container against the bookworm build**:
  `determinism_matches_the_committed_reference` passes, so the state hashes are
  the ones committed in `crates/core/src/hash.rs` and the two builds are
  interchangeable for the simulation, not merely both runnable. This is the check
  that matters; a matching telemetry line would only have agreed to two decimals.

  ```sh
  podman run --rm -v "$PWD:/src" -w /src \
      -e CARGO_HOME=/src/data/appimage/container/cargo \
      -e CARGO_TARGET_DIR=/src/data/appimage/container/target \
      oag-appimage-build:bookworm \
      cargo test --release -p oag-core --test determinism
  ```

  (`cargo test`, not `cargo nextest`: the image has no nextest, and this is the
  one place in the project that runs the plain harness.)
- the packaged file itself, run out-of-repo through the same boot-to-race smoke
  test as the native one: it reached `Launch Game`, loaded track and ship, and
  wrote a rendered frame.

The container build is named `OpenAntiGrav-x86_64-portable.AppImage`, the native
one `OpenAntiGrav-x86_64.AppImage`, so a directory holding both says which is
which - the failure this whole section exists to prevent is a cryptic
`GLIBC_2.44' not found` on the Deck from having copied the wrong file. Both
recipes also print the floor next to the filename they produced.

The image is about 1 GB and takes a couple of minutes to build, once. The
container's registry and target directory are bind-mounted into
`data/appimage/container/`, deliberately separate from the host's `target/`: the
two builds use different libcs and would otherwise invalidate each other's
incremental state on every switch. Both are gitignored, and deleting them is
always safe.

Two alternatives, neither needed now: `cargo-zigbuild`
(`--target x86_64-unknown-linux-gnu.2.34`) does the same job without a
container, and pinning old symbol versions with `.symver` directives works but is
fragile and needs revisiting whenever glibc adds a version.

**The Deck itself is now established from Valve's own package mirror, though
still not confirmed on physical hardware.** SteamOS is built from
`steamdeck-packages.steamos.cloud`, a publicly browsable Arch mirror with one
repo set per SteamOS branch (`core-3.5`, `core-3.7`, `core-3.8`, ...). Its
`core-<branch>/os/x86_64/` listings give glibc's version directly:

| SteamOS branch | glibc |
| --- | --- |
| 3.5 | 2.37 |
| 3.7 | 2.40 |
| 3.8 (current stable, 2026-08) | 2.41 |
| 3.9 (preview) | 2.43 |

Every branch back to 3.5 clears the 2.34 floor with rising margin - this
supersedes the only figure found before (2.33, from a 2022 forum post, likely
SteamOS 3.0-3.3 era). The remaining gap is that this is the repo Decks update
*from*, not a read of an actual Deck's installed `libc.so.6` - a Deck that has
gone a long time without updating could in principle sit on an older branch
than `core-rel` serves today. That is still confirmed, if it ever happens, by
step 4 of [running it on a Steam Deck](#running-it-on-a-steam-deck): run it
from a terminal, and either it starts or it names the version it wanted.

## The window/taskbar icon

[`assets/icons/64x64.svg`](../../assets/icons/64x64.svg) is the one source for
every place this project's icon appears; `oag_game::icon` rasterises it and
nothing hand-redraws it a second time. Two consumers, one function:

- `app/window.rs`'s `window_icon` hands winit an `Icon` at window creation
  (`app/gpu.rs`), which reaches the titlebar, alt-tab and, **on X11 only**,
  the taskbar.
- `oag-game --write-icon FILE --icon-size N` rasterises the same SVG to a
  PNG and exits, touching no disc and no window. `scripts/build-appimage.sh`
  and `scripts/install-desktop-file.sh` both call it.

**Wayland has no window-icon protocol**, so `winit`'s Wayland backend
implements `set_window_icon` as a no-op (checked directly against its
source) - a taskbar under niri, or any other Wayland compositor, never sees
the call above at all. What it reads instead is the window's app_id
(`app/gpu.rs` sets it to `oag-game` via `with_name`, the same field X11's
`WM_CLASS` uses) looked up against an **installed** `.desktop` entry, whose
`Icon=` key is then resolved through the user's icon theme. A packaged
AppImage installs that entry as part of assembling the AppDir (see
[what is bundled](#what-is-bundled)); `cargo run`/`just play` out of a
checkout installs nothing, so a Wayland taskbar has nothing to resolve the
running game's app_id against until you run:

```sh
just install-desktop-file
```

which builds a release binary if one is not already there, writes
`oag-game.png` at 64px and 256px into
`~/.local/share/icons/hicolor/*/apps/`, and writes
`~/.local/share/applications/oag-game.desktop` with `Exec=` pointing at the
absolute path of the binary it just built (there is no `oag-game` on `PATH`
outside an AppImage's own mount). Safe to re-run after every rebuild; safe to
remove by deleting the files it prints at the end.

## Where the disc image comes from

The AppImage ships no image, so finding the player's own is the one thing
packaging has to answer. [`crates/source/src/source.rs`](../../crates/source/src/source.rs)
is the answer, and the first hit wins:

| Order | Where | For |
| --- | --- | --- |
| 1 | the command-line argument, verbatim | `oag-game ~/roms/pulse.chd`, and everything scripted |
| 2 | `$OAG_IMAGE` (a file or a directory) | a fixed location, set once in a launcher script |
| 3 | `settings.toml`'s `[source] image` | a player who always plays off one disc, saved between runs |
| 4 | `data/images/` under the current directory | the repository checkout, which is what `just play` uses |
| 5 | the AppImage's own directory, then `images/` in it; with no AppImage, the directory the running executable is in (the Windows zip), then `images/` in it | **portable mode**: copy the program and the image into one folder |
| 6 | `<data dir>/oag/images/`: `~/.local/share/oag/images/` on Linux, `%APPDATA%\oag\images` on Windows, `~/Library/Application Support/oag/images` on macOS | a stable per-user location |

The first three are a player *stating* which source they want and the last
three are the engine guessing, and that line matters: **a guess with more than
one answer is shown rather than resolved.** Steps 4 to 6 holding several images
opens the [disc chooser](oag-game.md#finding-the-disc-image) instead of taking
the first; a stated source never does.

Within a directory, the seven normalised names from
[`data/README.md`](../../data/README.md) are tried first, in this order:
`pulse-psp-eu.chd`, `pulse-psp-usa.chd`, `pulse-ps2-eu.chd`, `pure-psp-eu.chd`,
`pure-psp-usa.chd`, then `hdfury-ps3-eu-dec.iso` and `hdfury-ps3-eu.iso`.
Europe comes before the USA pressing wherever a title has both (project
policy, 2026-10-07). Pulse's own names come first because that is the
platform the implementation follows; the others are recognised so a directory
holding only one of them is found by name rather than by alphabetical luck.
Pure and HD/Fury both boot their own front ends - HD's off a chain its XML
declares rather than one anyone has watched, which every boot of it says out
loud ([ADR-0025](../architecture/adr/0025-a-boot-chain-carries-its-provenance.md))
- though neither is played past the menus yet. After the known names, any
`.chd` or `.iso` in alphabetical order is tried - so an image under whatever
name the player's own dump has still works, and two runs in the same directory
always list them in the same order.

Portable mode reads **`$APPIMAGE`'s directory**, the AppImage file's own
location, or, when `$APPIMAGE` is unset, the folder the executable sits in
(added 2026-10-07 so an unzipped Windows build works from any folder, and tested
in `oag-source`; inside an AppImage the executable is under `$APPDIR`, which is
why `$APPIMAGE` is asked first). `$APPDIR`, the mounted read-only package, is deliberately never
searched: looking inside the package would invite someone to bundle an image
into it, which is the one thing that must never happen. A unit test asserts the
search path contains neither.

When nothing is found, the error lists every directory that was tried. For a
"copy two files into a folder" workflow, that message is the entire interface.
A windowed run with nothing named shows the same news on a screen instead
(`NO DISC IMAGE FOUND`, naming the per-user folder and the file endings that
work), since a double-click has no terminal; the full list still goes to the log.

Wipeout 2048 ships as an extracted Vita package (a directory, not a disc
image - see [`data/README.md`](../../data/README.md)), so it is not one of the
seven names above and the [disc chooser](oag-game.md#finding-the-disc-image)
finds it through a parallel search, `package_search_path()`, over the same
guessed locations as steps 4-6 above with `extracted/vita` standing in for
`images`: `data/extracted/vita` under the current directory; beside the
AppImage, both the directory itself (a package dropped straight in) and its
own `extracted/vita` subdirectory; and `~/.local/share/oag/extracted/vita`.
[`scripts/push-game-data.sh`](../../scripts/push-game-data.sh) (`just push-data deck`)
copies a checkout's `data/extracted/vita` packages to the last of those on the
remote, so a Deck finds them the same way it finds `data/images`.

Wipeout Pure's PSN DLC packs ship encrypted and the engine does not decrypt them
([ADR-0116](../architecture/adr/0116-no-decryption-of-pure-dlc.md)); a pack
decrypted from the player's own copy goes in `dlc/` like any other.

The caches (decoded sounds, unpacked DLC and the rest) follow the same
reasoning: `data/cache/<what>` in a checkout (recognised by a `data/`
directory existing), and `~/.cache/oag/<what>` otherwise, rather than
scattering a cache through whatever folder the AppImage was run from. Deleting
any is always safe. Movies write nothing.

## Gamepad

Hardcoded, on purpose, and living next to the keyboard mapping in
[`crates/input/src/pad.rs`](../../crates/input/src/pad.rs): same abstract button
layer, no remapping UI, no Steam Input integration (that stays planning, see
[modern features](../overview/modern-features.md#steam-input)). Steam Input needs
no integration to work anyway - it presents the user's configuration as an
ordinary gamepad, which is what this reads.

| Pad (Deck / Xbox layout) | Abstract button or axis | Notes |
| --- | --- | --- |
| Left stick | `stick_x`, `stick_y` | Analog, 15% deadzone rescaled so full travel still reaches 1 |
| D-pad | `up` / `down` / `left` / `right` | Also drives the axes, digitally, the way the keyboard does |
| A (South) | `cross` | Thrust and "activate", the original's own convention |
| B (East) | `circle` | "Cancel" |
| X (West) | `square` | |
| Y (North) | `triangle` | |
| L1 | `l`, `airbrake_left` = 1 | The left airbrake |
| R1 | `r`, `airbrake_right` = 1 | The right airbrake |
| **R2** | `cross`, past 25% travel | **Thrust.** Interpretation, not a binding: the snapshot has no analog throttle, because the original's thrust is the cross *button* |
| **L2** | `airbrake_left` **and** `airbrake_right`, analog | **"Brake".** Interpretation: the original's action set has no brake, and both airbrakes is the closest an anti-gravity ship gets. Deliberately sets no button bit, which would quantise the analog value to 0 or 1 |
| Start | `start` | Skips the intro |
| Select / Back | `select` | |

Right stick, L3/R3, the Mode button and the Deck's back paddles are unbound.

Two structural points, because both are easy to get wrong later:

- **All devices merge into one button state.** `oag_input::Controls` owns the
  single `Input`, and the keyboard's and the pad's held masks are OR'd together
  *before* the edges are computed. A press seen on two devices is one press, and
  `Input::consume_press` - which the front end needs, so one START does not both
  skip the intro and pick a language - has exactly one place to clear it.
- **The startup line lists what `gilrs` calls a gamepad**, which is not always
  one: a keyboard's HID system-control interface shows up as
  `Keychron K2 Pro System Control` on the development machine. Harmless - an
  unmapped device reports none of the buttons this polls, so it contributes
  nothing - but it is why that line is not proof a real pad was found.
- **A machine with no pad is not an error.** `gilrs` failing to open prints one
  line and the session carries on keyboard-only, which is what every headless
  capture and every CI run is. The mapping itself is free functions over plain
  values (`pad::map_button`, `pad::resolve`), so `just test` covers every case
  with no device attached.

## Running it on a Steam Deck

`just deploy deck` (`scripts/deploy-to-deck.sh`) builds
`just appimage-portable` and rsyncs (falling back to `scp` if the remote has no
rsync) the AppImage onto the Deck's `~/Desktop`. It copies no game data.

`just push-data deck` (`scripts/push-game-data.sh`) does the data, one row per
thing in an fzf multiselect: each disc image under `data/images/`, each DLC zip
under `data/dlc/`, each unpacked 2048 package under `data/extracted/vita/`, each
Omega package under `data/extracted/ps4/` (its `.psarc` archives only - the nine
`oag_omega` mounts, not `eboot.bin`, `sce_sys/`, `sce_module/` or the disc maps;
the base extract alone is about 41 GB). Each
row is marked `on device`, `partial` (some files missing or a different size) or
`-`, from one `find`/`stat` of the remote. Selected rows go to
`<XDG_DATA_HOME>/oag/{images,dlc,extracted/vita,extracted/ps4}` there - the
same places [`crates/source/src/source.rs`](../../crates/source/src/source.rs)
and [`crates/source/src/dlc.rs`](../../crates/source/src/dlc.rs) already search,
so nothing needs setting on the Deck side - and only missing or changed files are
copied. Nothing on the device is deleted. `just push-data android` is the same
picker for a phone ([android.md](android.md)).

Only what `oag-game` reads is offered, because a Deck's disk is small. Raw
packages (`*.pkg`, and their `*.sha256`) are never offered, since the game reads
the extracts and never a package; nor is the encrypted `hdfury-ps3-eu.iso`, which the game refuses. A Deck that has none of Omega's archives does not list Omega in the
launcher: `ps4_search_path()` in `crates/source/src/source.rs` offers it only
when `extracted/ps4/omega-eu-patch/uroot/data09.psarc` exists.

```sh
just deploy deck                    # deck@steamdeck, or $OAG_DECK_HOST
just deploy deck user@host          # a different target
just deploy deck --dry-run          # show the plan, change nothing
just deploy deck --skip-build       # sync an AppImage already built
just deploy deck --fast             # thin LTO + mold, a quick dev loop ("A fast local build")
just push-data deck                 # pick game data, see what is there
just push-data deck user@host 'images/pulse-*' 'dlc/*'   # no picker
just push-data deck --dry-run       # pick, then only list what would go
```

Deployment itself is not yet verified on real hardware - `--dry-run` first is
worth it the first time against a new host. If something goes wrong, these are
the same steps by hand, in Desktop Mode:

1. Copy two files into one folder, e.g. `~/Games/OpenAntiGrav/`:
   `OpenAntiGrav-x86_64-portable.AppImage`, and your own disc image (named
   `pulse-psp-eu.chd`, or anything ending `.chd`/`.iso`).
2. `chmod +x OpenAntiGrav-x86_64-portable.AppImage`, which plain `scp` does not
   preserve (`just deploy deck` does this explicitly either way).
3. Run it from a terminal the first time, so its output is visible:
   `./OpenAntiGrav-x86_64-portable.AppImage`. Expect the archive report, then
   the intro.
4. If it exits with a `GLIBC_...' not found` message, the AppImage was built
   natively: rebuild with `just appimage-portable` and copy that one over. See
   [the glibc floor](#glibc). Whatever version the message names is the Deck's
   own glibc, so please record it - it is the number that section is missing.
5. The intro decodes in process; it needs no `ffmpeg` on `$PATH`.
6. `--race` goes straight to a ship on a track, which is the fastest way to test
   that the pad is being read at all.

To launch it from Game Mode, add it through Steam's "Add a Non-Steam Game". That
route has not been tried either, and Steam Input will present its own
configuration as an ordinary gamepad rather than needing anything from the
engine.

### Under gamescope: the window is not 6x the size

**Cause (measured, Steam Deck in gaming mode, 2026-10-14).** gamescope runs two Xwaylands
(`--xwayland-count 2`). Both report a 3840x2160 screen, but `xrandr --display :0` says
`1600mm x 900mm` (96 dpi, scale 1) and `xrandr --display :1` says `100mm x 160mm`. winit's X11
backend derives the scale factor from that physical size and reads `:1` as **scale 6**, so a
`LogicalSize` of 1440x816 became an 8640x4896 surface, and the maintainer's `window_size =
"2560x1440"` a 15360x8640 one. `--max-scale 2` and the 1280x800 nominal size play no part; a
previous member's 7680x4800 was a 1280x800 window times the same 6. `:0` is not affected.
Which display a Steam library launch lands on was not observed (Steam itself is on `:0`, and
`STEAM_MULTIPLE_XWAYLANDS=1` is set); a launch on `:1` is the case that breaks.

**Evidence** (Pulse PSP EU, `--race`, windowed 2560x1440, vsync as default, release `znver2`
AppImage, Deck load average 0.3, the game's own `frame timing` line, a launch environment copied
from Steam's: `ENABLE_GAMESCOPE_WSI=1`, `GAMESCOPE_WAYLAND_DISPLAY`, `XDG_CURRENT_DESKTOP=gamescope`,
`SteamDeck=1`):

| Build | Display | Reported scale | Inner size | Frames per second |
| --- | --- | ---: | --- | ---: |
| before | `:1` | 6 | 15360x8640 | **5** (acquire waits 222 ms) |
| before | `:0` | 1 | 2560x1440 | 108 |
| after | `:1` | 6 | 2560x1440 | **107** |
| after | `:0` | 1 | 2560x1440 | 109 |

**Fix.** `window::is_gamescope` decides by gamescope's own signals, any of
`GAMESCOPE_WAYLAND_DISPLAY`, `XDG_CURRENT_DESKTOP=gamescope` or a monitor named `gamescope` (the
last holds for a launch over ssh with a bare environment, which is how it was first seen); it
does not ask whether the machine is a Deck. Under gamescope the window size is requested as
physical pixels (`window::request_size`), held to the monitor's size, and the position uses scale 1
(`window::effective_scale`). The same function sizes a window changed from the settings menu.
A desktop takes a logical size at the reported scale, with one exception:

**On a desktop: a scale that cannot be right (measured, KDE on X11, 2026-12-23).**
`xrandr` gives one panel as 1280x800 pixels and `60mm x 60mm`; winit reads that as scale 4.5, so the
1440x816 window opened at 6480x3672 (`xwininfo`) and a Modesto race logged about 105 frames over
40 ms every 5 s. With the scale forced to 1 (`WINIT_X11_SCALE_FACTOR=1`) the window is 1440x816 and
an eight-ship race logged two such frames in about a minute, both early on. `window::window_scale` refuses a reported scale that
makes the window more than twice its monitor on either axis and uses the setting's own pixels (the
bound is chosen, not measured: Wayland rounds a fractional scale up here, so a fitting window can look slightly too large).

**Borderless was affected too, through the surface (measured on the Deck, 2026-10-14).** The
request was fine (`window: requested 3840x2160 logical` was only a label), but winit's X11 backend
reads a freshly fullscreened window's `inner_size()` as the monitor's size times its scale, so
the first surface was configured from 23040x12960 (3840x2160 x 6) and only the device texel limit
caught it:

```
[INFO ] window: requested 3840x2160 logical, scale 6, inner 23040x12960, fullscreen true
[WARN ] surface 23040x12960 is past the device's 16384 texel limit; configured 16384x12960
```

The first `Resized` then brought it back to 3840x2160. `window::surface_size` /
`window::held_to_monitor` now hold every size a surface is configured from (the first surface, a
recreated one, a further window's, and `WindowEvent::Resized`) to the monitor's size under
gamescope; the window line logs both, `inner 3840x2160 (winit reports 23040x12960)`. After, on the
Deck: `inner 3840x2160`, no clamp warning, `surface=3840x2160` in every frame-log line.
Seat windows (`session/windows.rs`) take the same `effective_scale` for their placement.

**Windowed is borderless under gamescope (decision 2026-10-14).** A window frame
means nothing there, so `window::effective_mode` opens a `windowed` setting as `borderless` at
the output's size, for the main window, the seat windows and a change from the settings menu
(`Session::apply_window`). It is a runtime mapping: the saved `window_mode` and `window_size` are
left alone, so the same settings file is a floating window on a desktop. What a player sees: the
WINDOW MODE row still reads WINDOWED, the game fills the screen, and WINDOW SIZE has no effect.
Measured on the Deck with a Steam-like environment (ssh launch, `:1`, Pulse PSP EU, autopilot,
`pause_on_focus_loss = false` because an ssh launch never holds focus): the surface becomes the
Xwayland screen, 3840x2160, and the race runs about 58 fps for the first six seconds and about
23 fps after, against 107 fps for the same race windowed at 2560x1440 before this change. The
Xwayland screen is 3840x2160 on both `:0` and `:1`, larger than the 1280x800 panel; whether a
Steam launch sees a smaller screen is not measured (launching through Steam is not allowed in
these runs), so a Deck player may want a render scale setting below 100 %.

**Why the 4K output dropped from 58 to 23 fps (measured on the Steam Deck, 2026-10-14, Pulse PSP
EU, `--race --autopilot`, the `znver2` AppImage, borderless at 3840x2160, render scale 100).**
It is not a one-off drop after six seconds. The frame rate follows the circuit: the first six
seconds are an easy stretch (57 fps), the next stretch is the worst of the lap (23 fps), and the
75 s run swings between 23 and 73 fps every 10-15 s at the same seconds, run after run. The
`--frame-log` `gpu_ms` (the scene pass) swings 8-35 ms at a constant `render=3812x2160`.

| Hypothesis | Verdict | Evidence |
| --- | --- | --- |
| (a) thermal or power throttling | falsified | GPU clock 1600 MHz and busy 99-100 % through every drop (mean 1500-1550 MHz over a minute), power at the 15 W cap throughout, GPU 74-77 C; a run started on the already-hot Deck (fan 5300 rpm) reproduces the cold run's curve to 0.1 fps |
| (b) dynamic resolution | falsified | `target_fps` is off by default and the render size never changes (`render=3812x2160` on every line) |
| (c) a pass that switches on after the start | not a pass: track position | the same curve with no opponents (`--mode time_trial`: 23.2 fps min, 73.3 max, identical to the second) and with `--shadows off`, so neither the pack nor shadows; cost is linear in pixels: 35 ms at 3812x2160 against 10.1 ms at 1906x1080 for the same stretch |
| (d) swapchain or composition | falsified | at render scale 50 the surface stays 3840x2160 and the same stretch runs 58 fps worst, 137 best; `present_ms` follows `gpu_ms` |

The cause is fill cost: 8.2 Mpx per frame on a 1.6 GHz, 15 W RDNA2 part, with a stretch of the
circuit that overdraws about four times as much as the easy ones.

**The default (chosen, not measured).** A frame is drawn with at most 1920x1080 pixels
(`GAMESCOPE_PIXEL_BUDGET`) under gamescope when the player has chosen no render scale: at the
TV's 3840x2160 that is 50 % (1906x1080), at 2560x1440 75 %, at the panel's 1280x800 and below
100 % (unchanged). `RenderProfile::scale_for` decides, `render_scale_chosen` is the player's
side: the menu row and `--render-scale` set it, a file written before the flag reads as chosen
when it holds anything but 100, and a chosen scale always wins, 100 included. The RENDER SCALE
row shows the scale in use. Nothing is refused and no device class is asked: it is a default
keyed on gamescope's output size. Desktop and headless captures are untouched, so their pictures
stay byte-identical.

Measured on the Deck, borderless at 3840x2160, 62 s each, `--frame-log`, Steam-like environment
over ssh (mean fps over the run, worst second in brackets; split is `--windows 2`, which gamescope
folds into one window with two views):

| Case | Before (100 %, 3812x2160) | After (default, 1906x1080) |
| --- | --- | --- |
| Pulse, one view | 50.2 (23.1) | 112.3 (56.3) |
| Pulse, two views | 49.6 (23.5) | 104.2 (57.0) |
| HD/Fury, one view | 38.9 (15.9) | 77.8 (28.5) |
| HD/Fury, two views | 37.7 (15.4) | 69.1 (27.1) |

Pulse holds 60 fps at its worst second only just (56). HD's worst second (28 and 27) is the race's
first one, not a stretch of the circuit: one stalled frame at race start, a synchronous soundtrack
read on the `--race` route, fixed on 2026-10-19 (see
[HD GPU cost](../rendering/hd-gpu-cost.md#the-decks-28-fps-was-one-frame-at-race-start-2026-10-19-deck-hd-28fps)).
After that window HD's worst second is about 60 to 64 fps for one view and 56.6 for two. The
budget is one number for every title and was not tuned per title. GPU clock
over the "after" runs was 1400-1540 MHz mean, no throttling.

**Several windows.** gamescope maps every window of a client full-output at 0,0 (measured with
`xwininfo`: two oag windows, both 3840x2160+0+0, both viewable) and shows one of them, so seat
windows would overlap. Under gamescope a `--windows` / `--window-seats` layout is therefore
folded into one window holding every seat, cut up like a split screen
(`window::one_window_under_gamescope`, chosen, not measured; `--windows 2` logs
`multi-window: 1 window(s) holding slot 0 + slot 1`), and one `info` line at start says why.

**Menus under gamescope (2026-10-14, chosen, not measured).** gamescope
shows one window on one output, so what it cannot display is greyed, never blocked by GPU class:
the WINDOW LAYOUT screen offers one window (WINDOWS locked at 1 with the reason in place of its
hint, mode locked, no per-window MONITOR row; CUT and SEATS still work), and the WINDOW page's
MONITOR row offers `default` alone, dimmed with "GAMESCOPE SHOWS ONE DISPLAY" in the note slot
(`window::monitor_choices`; the stored monitor name is untouched, so it applies again off
gamescope). `--windows-fullscreen` has no per-monitor meaning there. Details:
`docs/rendering/multi-window.md`, "Under gamescope".

## Official mods

The project's own mods (`OpenAntiGrav/official-mods`, the `assets/mods/official`
submodule, ADR-0083) ship in every desktop build. Without them a release has no
RACE REMIX at all, because `oag-extras` no longer carries it.
`scripts/stage-official-mods.sh <dest>` copies each mod folder (`remix/`) into
`<dest>` and fails when the submodule is not checked out. Each target puts the
result in a `mods` folder that `oag_mod::mods_search_path` reaches by
`current_exe` (the macOS app's is `Contents/Resources/mods`, see below):

| Build | Where | Recipe |
| --- | --- | --- |
| Linux AppImage (both flavours, the Deck's included) | **inside the image**, `usr/bin/mods/remix` | `build-appimage.sh` |
| Linux tarball | `mods/remix` beside `oag-game` | `release.yml`, "Cut the tarball" |
| Windows zip | `mods/remix` beside `oag-game.exe` | `release.yml`, "Stage the zip" |
| macOS app | `Contents/Resources/mods/remix`; `packaged_mods` adds it for a program at `<name>.app/Contents/MacOS/<program>` | `build-mac-app.sh` |
| iOS app | `OpenAntiGrav.app/mods/remix`, beside the bundle's executable | `build-ios-app.sh` |
| Android APK | `assets/official-mods/` plus `assets/official-mods.index`, unpacked on first launch to `<files dir>/assets/mods/official` | `build-apk.sh` |

**AppImage: inside the image, with a second search entry, not an archive beside
the file.** A player downloads one file and runs it; a `mods/` folder beside it
would need an archive around the AppImage and would be lost the first time the
file is moved. `current_exe` inside a mounted AppImage is `$APPDIR/usr/bin/oag-game`,
so `mods_search_path` now adds both `mods` beside the `.AppImage` file (a
player's own mods) and `mods` beside the program (the official ones); before, the
`APPIMAGE` directory replaced the program's. `just deploy deck` goes through
`build-appimage.sh` and so ships the mod too; it initialises the submodule in its
detached worktree first.

`release.yml` checks out with `submodules: true` for the Linux, Windows and
macOS jobs (the checkout action cannot pick one submodule, so `assets/mods/examples`
comes with it and is not packaged). `nightly.yml` calls `release.yml`, so it needs
no change; the `android:` and `ios:` jobs check out with `submodules: true` too
(the stage script fails without them). The web build carries them as zips beside the
module ([web.md](web.md#official-mods)); `pages.yml` checks out with
`submodules: true` too. Not covered, named open in the Remix handover thread: the AUR
PKGBUILDs.

**macOS: `Contents/Resources`, not `Contents/MacOS`.** `codesign` treats everything under
`Contents/MacOS` as code to seal; data belongs in `Contents/Resources`. The first
nightly that staged the `slipstream` mod there (a nested tree with executable-bit
files, `guest/.cargo`, a Cargo project and a wasm) failed `codesign --force --deep -s -`
with "bundle format unrecognized, invalid, or unsuitable", and `macos` has failed every
nightly since (publish is skipped when any build fails). The two mods before it
(`remix`, `hd-medals`) signed there. Which of slipstream's traits trips `codesign` is
not pinned (no macOS to run it on); the build now stages under `Resources/mods`, clears
the executable bits on the staged copy (mod files are read, never run) and seals
without `--deep` (the bundle's only code is `Contents/MacOS/oag-game`; the verify
still runs `--deep --strict`). `packaged_mods` recognises `Contents/MacOS/<program>`
by path shape and adds `Contents/Resources/mods`; the shape test runs on Linux
(`a_program_in_a_macos_bundle_also_searches_the_resources_folder`). Verified on
2026-12-24: the nightly (run 51510400492) and the v0.5.0 `macos` jobs signed and uploaded it.

**Phones.** iOS is unchanged: the bundle's executable sits in `OpenAntiGrav.app/`, so
`packaged_mods` already searches `OpenAntiGrav.app/mods`, and the build script stages
there (not run on a Mac: the recipe is the macOS one, read only). The iOS job signs
the same three mods with the same `codesign --force --deep -s -` at the bundle root
and passed on the nightlies where macOS failed, so the failure is specific to
`Contents/MacOS`. Android has no folder beside an executable and the mod loader
(`Mod::open`, the wasm host, the shader and fx loaders) reads file paths, so reading
through the NDK `AssetManager` would be a second `Container` backend. Instead
`build-apk.sh` writes the staged mods into the APK's `assets/` and an index of
`size sha256 path` lines beside them (the NDK lists an asset folder's files, never
its subfolders, so the app cannot walk the tree). `android_main` calls
`oag_mobile::android::install_official_mods(oag_mod::OFFICIAL)`: the working
directory is already the app's files directory (`oag_mobile::android::prepare`), so
`assets/mods/official` there is the path `mods_search_path` lists for a checkout's
submodule, and nothing in `oag-mod` changed. The index is the stamp: a copy sits in
the unpacked folder, equal bytes mean current, and any difference writes the new tree
beside it and swaps it in whole (a mod a newer build dropped does not linger; an
interrupted copy leaves `official.new`, cleared next launch). It runs on the activity's
thread before the event loop and the window exist, so no frame waits on it; the 53
files (3.5 MB) took 3 ms to write on a desktop disk. A failure is a `warn`, the
game starts without the mods; success is a `debug` line. The logic is
`oag_mobile::packaged` (host-tested, including that `oag_mod::search` opens what it
wrote); `scripts/stage-official-mods.sh` is shared, so no mods staged is still a
build error. The mods' screenshots ride along (the AppImage ships them too).

## AUR packages

Two PKGBUILDs live in [`packaging/aur/`](../../packaging/aur/), each with its
generated `.SRCINFO`. Both install only the engine (`/usr/bin/oag-game`, the
desktop entry, the generated icon, both licences and `licences/`); no game
content, and both `provide`/`conflict` with `openantigrav`.

| Package | Builds | Notes |
| --- | --- | --- |
| `openantigrav-bin` | nothing: repackages `OpenAntiGrav-<pkgver>-linux-x86_64.tar.gz` from the GitHub Release ([releases](releases.md)) | `pkgver` is the tag without `v`. `sha256sums` is `SKIP` until a release exists: copy the tarball's line from the release's `SHA256SUMS` or run `updpkgsums`. |
| `openantigrav-git` | `cargo build --frozen --release -p oag-game` from `main` | `pkgver()` is `git describe --long --tags --match 'v*'`, falling back to `r<count>.<hash>` while no tag exists. `.SRCINFO` carries a placeholder `pkgver`; regenerate it. |

**Why distro `cargo`, not rustup.** `rust-toolchain.toml` pins 1.101.0 for CI
reproducibility, but a package builds with the packaged toolchain, and Arch's
`rust` only has to reach the 1.100 MSRV (`Cargo.toml` `rust-version`). `rustup`
conflicts with `rust` in a chroot, so `makedepends` names `cargo`;
`RUSTUP_TOOLCHAIN=stable` keeps a build on a machine that has rustup working.
`clang` is for `libspa-sys`' bindgen. `options=(!lto)` is required: with makepkg's default `-flto` the link fails with `undefined symbol: spa_format_parse_libspa_rs`, because `libspa-sys`'s C shim becomes LTO bitcode that `rust-lld` cannot link (observed 2026-10-07). `libpipewire` is a hard dependency (see [what is bundled](#what-is-bundled)); the
Vulkan driver is optional, since lavapipe gives a CPU adapter.

**Verified 2026-10-07** (local, nothing published): `openantigrav-git` built with
`makepkg` in a clean directory (`devtools` is not installed here, so no chroot
build; the build ran against this machine's rustup 1.99.0 `stable`, not Arch's
`rust`). `openantigrav-bin` built against a tarball cut with the same
`scripts/build-appimage.sh --container` binary and staging commands `release.yml`
uses. `namcap` on both PKGBUILDs and packages is clean apart from advisory
warnings (see the lane report). Both packages unpacked into a scratch root and
ran `oag-game --dry-run` against a Pulse image. `pacman -U` was not run.

### Publishing (the maintainer's steps)

Nothing here is automated, and nobody but the maintainer pushes to the AUR.

1. After the draft Release is published, in `openantigrav-bin/`: set `pkgver`,
   `updpkgsums`, `makepkg --printsrcinfo > .SRCINFO`, test with
   `makepkg -f` (or `extra-x86_64-build` from `devtools`).
2. `git clone ssh://aur@aur.archlinux.org/openantigrav-bin.git aur-bin`, copy
   `PKGBUILD` and `.SRCINFO` in, `git add`, `git commit`, `git push`.
3. For `openantigrav-git`, the same with `ssh://aur@aur.archlinux.org/openantigrav-git.git`;
   run `makepkg --printsrcinfo > .SRCINFO` after a build so `pkgver` is current.
   It needs no update per release.

## Nightly builds

A rolling pre-release, rebuilt from `main` once a day by
`.github/workflows/nightly.yml`. Download it from
`https://github.com/<owner>/OpenAntiGrav/releases/tag/nightly`.

- **When.** Cron `0 1 * * *` (UTC): 03:00 CEST in summer, 02:00 CET in winter, so
  it always lands in the 02:00-03:00 CET window. GitHub may start a scheduled
  run late or drop one, schedules fire from the default branch only, and GitHub
  pauses them after 60 days with no repository activity. A manual run from the
  Actions tab (`Nightly`, optional `force`) works any time.
- **Skip rule.** A first job reads the `nightly` tag through the API. If it
  already points at `main`'s HEAD, nothing is built and the run ends in seconds;
  `force` overrides that.
- **What a run does.** Calls `release.yml` (the same Linux AppImage and tarball,
  Steam Deck AppImage and Windows zip jobs, and the same `check-leakage.py --dir`
  audit of each artifact), then moves the `nightly` tag to the commit, creates or
  updates a **pre-release** (not a draft, never "latest"), uploads the new files
  and only then deletes the old ones, so a failed upload leaves yesterday's files.
  The publish job downloads only the seven release artifacts (`linux`, `linux-arm64`,
  `steamdeck`, `windows`, `android`, `macos`, `n3ds`). A nightly builds no server archive
  ([releases.md](releases.md#the-server-archive)). The `web-dist` artifact of the same run is the Pages
  deploy's input and never becomes a release asset.
- **Names and version.** `OpenAntiGrav-nightly-<yyyymmdd>-<sha7>-<platform>.<ext>`
  plus `SHA256SUMS`. The binary reports `<version>-nightly (<sha7>)`, the workspace version, in `--version`
  and the log header: the workflow sets `OAG_VERSION_SUFFIX=-nightly`, which
  `crates/game/build.rs` embeds (`oag_game::BUILD_VERSION`) and
  `scripts/build-appimage.sh` forwards into the container. A tagged release
  leaves it unset.
- **`downloads.json` lists the files by platform** (2026-12-15): `channel`, `date`,
  `commit` and `files` (`windows`, `mac`, `linux`, `linux-tar`, `linux-arm64`,
  `linux-arm64-tar`, `steamdeck`, `android`, `3ds`).
  Its own name never changes, so the website's `/download/nightly/<platform>` links read
  it to find that night's file. Renaming it or a key breaks those links; they then open
  the release page.
- **Unsigned and unstable.** Built from whatever `main` holds, with no manual
  testing. Use a tagged release for anything that matters.
- **The arm64 Linux build is included** (2026-12-23): an AppImage and a tarball from the
  `linux` job's `linux-arm64` row, built natively on `ubuntu-24.04-arm` by the same
  `build-appimage.sh --container` (Debian bookworm, so the same glibc floor). The row is
  `continue-on-error`: a failure leaves the two files out of that night's release and out
  of `downloads.json`, and holds nothing else back. A tagged release does not attach it.
- **The New 3DS program is included** (2027-01-01): `OpenAntiGrav-nightly-...-3ds.zip`
  ([releases.md](releases.md#the-3ds-archive)). `continue-on-error` like the arm64 row: a
  failure leaves it out of that night's release and out of `downloads.json`.
- **The macOS app is included** (2026-10-12): `OpenAntiGrav-nightly-...-macos-arm64.zip`,
  an ad-hoc signed `OpenAntiGrav.app` that is not notarized. The release notes say how
  to open it; [macos.md](macos.md) has the rest, and the disabled signing hook.
- **The iOS build is not published** (2026-10-12): `release.yml`'s `ios` job builds an
  `.ipa` as a workflow artifact only. It is `continue-on-error`, outside `release`'s
  `needs` and outside both download patterns, so a failure cannot hold the nightly
  back and a success is not attached to it. See [ios.md](ios.md).
- **The Android APK is included** (2026-10-07), signed with the repository's stored
  sideload key (secrets `OAG_APK_KEYSTORE_B64` and `OAG_APK_KEYSTORE_PASS`; today the
  maintainer's local `~/.android/oag-debug.keystore`), so it installs over a local
  `just apk` build and the reverse, with no uninstall (`just deploy android` is an app of its own,
  [android.md](android.md)). Without the secret
  the job falls back to a throwaway key. Its `versionCode` is the build's UTC time as
  `yydddHH`, the same rule `scripts/build-apk.sh` uses locally, so whichever APK was
  built later always installs over an app of the same id (a nightly is an app of its own
  since 2026-12-24, [android.md](android.md)); a run number would not do that, since local builds
  have none. `nightly.yml` calls `release.yml` with `secrets: inherit`; a called
  workflow gets no secrets otherwise, which is why the first nightly skipped the key.
- **The container-built binary never runs on the runner.** It links libpipewire,
  which the runner image lacks, so `build-appimage.sh --container` writes
  the icon inside the image and the tarball step copies that icon from the AppDir.
  The Android job installs libpipewire-dev because `build-apk.sh` builds and runs the
  host `oag-game` for the launcher icons.
