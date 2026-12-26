#!/usr/bin/env bash
#
# Packages oag-game as a single-file AppImage for the architecture it runs on
# (x86_64 or aarch64).
#
# The target is a Steam Deck: SteamOS has an immutable root filesystem, so the
# fastest possible feedback cycle is one file copied over and run, with no
# runtime to install and no package manager to unlock. See
# docs/tools/packaging.md for why AppImage rather than Flatpak, and for what is
# and is not bundled.
#
# **No game content is ever packaged.** The AppImage is the engine; the player
# supplies their own disc image, which the game looks for beside the AppImage
# among other places (crates/source/src/source.rs). This script refuses to build
# if anything that looks like game content has found its way into the AppDir.
#
# Usage:
#   scripts/build-appimage.sh [--out <file>] [--container] [--skip-build]
#                             [--binary <path>] [--no-strip]
#                             [--target-cpu <cpu>] [--fast]
#
#   --container  Build inside Debian bookworm (glibc 2.36) instead of natively,
#                so the AppImage also loads on a distribution older than this
#                one - which is the whole point on a Steam Deck. Needs podman or
#                docker; see docs/tools/packaging.md#glibc.
#   --target-cpu Build with -C target-cpu=<cpu>, in a target directory of its
#                own, and name the AppImage after it. `znver2` is the Steam
#                Deck's core, which `just appimage-deck` passes; the binary then
#                refuses to start on a CPU without AVX2/FMA/BMI2. See
#                docs/tools/packaging.md, "A CPU-tier build".
#   --fast       A local edit-deploy loop, never a release: the dist profile with
#                thin LTO, 16 codegen units, incremental and no debug info
#                instead of fat LTO and one unit, linked with mold (a --container
#                build uses an image with mold added, Containerfile.fast). Its own
#                target directory and an AppImage named `-fast`, so it never
#                touches the release build's state. Runs slower than a release
#                build; do not measure performance with it. See
#                docs/tools/packaging.md, "A fast local build".
#   --binary     Package a binary built elsewhere. Implies --skip-build. Must
#                run on this host: the icon step below invokes it directly
#                (--write-icon), so a binary for another OS/arch needs its
#                icon supplied some other way. A --container build runs the
#                icon step inside the container instead, because the binary
#                links libpipewire and the host may not have it.
#
# Environment:
#   APPIMAGETOOL      appimagetool to use. Default: downloaded into data/tools/.
#   CONTAINER_ENGINE  podman or docker. Default: whichever is installed.

set -euo pipefail

# The names `uname -m`, appimagetool and its `ARCH` share.
arch="$(uname -m)"
APPIMAGETOOL_URL="https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-$arch.AppImage"

project_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
tools_dir="$project_root/data/tools"
work_dir="$project_root/data/appimage"
app_dir="$work_dir/AppDir"
# Empty until the build mode is known: a --container build gets its own name, so
# the two never overwrite each other and the file says which it is. The whole
# point of the container build is that the native one does not start on an older
# glibc, and a directory holding one unlabelled AppImage cannot answer which one
# is sitting there.
out=""

# The glibc a --container build is expected to produce, and the version this
# script stops warning about. Debian bookworm's.
PORTABLE_FLOOR="2.36"

# Tag of the image built from packaging/appimage/Containerfile.
CONTAINER_IMAGE="oag-appimage-build:bookworm"
# The same image with mold added (packaging/appimage/Containerfile.fast), for --fast.
FAST_IMAGE="oag-appimage-build:bookworm-mold"

skip_build=0
strip_binary=1
container=0
binary=""
target_cpu=""
fast=0

while [[ $# -gt 0 ]]; do
    case "$1" in
        --out)        out="${2:?--out needs a value}"; shift 2 ;;
        --container)  container=1; shift ;;
        --binary)     binary="${2:?--binary needs a value}"; skip_build=1; shift 2 ;;
        --skip-build) skip_build=1; shift ;;
        --no-strip)   strip_binary=0; shift ;;
        --target-cpu) target_cpu="${2:?--target-cpu needs a value}"; shift 2 ;;
        --fast)       fast=1; shift ;;
        # Print the header comment block, however long it happens to be.
        -h|--help) awk 'NR>2 && /^#/ {sub(/^# ?/,""); print; next} NR>2 {exit}' \
                       "${BASH_SOURCE[0]}"; exit 0 ;;
        *) echo "unknown argument: $1" >&2; exit 2 ;;
    esac
done

die() { echo "error: $*" >&2; exit 1; }
step() { printf '\n\033[1m==> %s\033[0m\n' "$*"; }
warn() { printf '\033[1;33mwarning:\033[0m %s\n' "$*" >&2; }

step "Building oag-game (dist${target_cpu:+, target-cpu=$target_cpu}$( (( fast )) && echo ', fast: thin LTO, mold, not for release' ))"

# Both build paths below read these. Empty for a baseline build, so nothing
# about one changes; a tier build gets its own target directory so the two
# never invalidate each other's incremental state.
rustflags="${target_cpu:+-C target-cpu=$target_cpu}"
target_suffix="${target_cpu:+-$target_cpu}"
# --fast: cargo's per-profile environment overrides, so Cargo.toml's dist profile
# stays what release.yml builds; a target directory of its own keeps the two
# builds from invalidating each other.
fast_env=()
if (( fast )); then
    fast_env=(CARGO_PROFILE_DIST_LTO=thin CARGO_PROFILE_DIST_CODEGEN_UNITS=16
              CARGO_PROFILE_DIST_INCREMENTAL=true CARGO_PROFILE_DIST_DEBUG=false)
    rustflags="${rustflags:+$rustflags }-C link-arg=-fuse-ld=mold"
    target_suffix="$target_suffix-fast"
fi

if [[ -n $binary ]]; then
    echo "using $binary"
elif (( container )); then
    engine="${CONTAINER_ENGINE:-}"
    if [[ -z $engine ]]; then
        for candidate in podman docker; do
            command -v "$candidate" >/dev/null 2>&1 && { engine="$candidate"; break; }
        done
    fi
    [[ -n $engine ]] \
        || die "--container needs podman or docker, and neither is installed. \
Build natively instead and mind the glibc floor this script prints."

    # Built every time rather than only when the tag is missing. An existing
    # image says nothing about *which* Containerfile produced it, and the
    # failure that costs is a bad one: a dependency added to the Containerfile
    # never reaches an image built before it, so the build keeps failing on a
    # missing library the file plainly installs. Layer caching makes an
    # unchanged Containerfile a sub-second no-op that touches no network.
    echo "building $CONTAINER_IMAGE (cached unless the Containerfile changed;"
    echo "the first build is ~1 GB and ~2 minutes)"
    "$engine" build -t "$CONTAINER_IMAGE" \
        -f "$project_root/packaging/appimage/Containerfile" \
        "$project_root/packaging/appimage"
    image="$CONTAINER_IMAGE"
    if (( fast )); then
        "$engine" build -t "$FAST_IMAGE" --build-arg "BASE=$CONTAINER_IMAGE" \
            -f "$project_root/packaging/appimage/Containerfile.fast" \
            "$project_root/packaging/appimage"
        image="$FAST_IMAGE"
    fi

    # A separate CARGO_HOME and target directory, both under the gitignored
    # data/, so a container build neither shares nor invalidates the host's
    # incremental state - the two use different compilers against different
    # libcs.
    container_target="$work_dir/container/target$target_suffix"
    container_cargo="$work_dir/container/cargo"
    mkdir -p "$container_target" "$container_cargo"

    # Rootless podman already maps the container's root onto this user, so
    # anything written to the mounts is owned correctly. Docker does not, hence
    # --user there; without it the mounted directories come back owned by root.
    engine_args=(--rm -v "$project_root:/src" -w /src
                 -e CARGO_HOME=/src/data/appimage/container/cargo
                 -e CARGO_TARGET_DIR="/src/data/appimage/container/target$target_suffix")
    # The container has no git, and a worktree's .git points outside the
    # mount, so build.rs is handed the hash `oag-game --version` prints: the
    # caller's `OAG_GIT_HASH` if set, else git's.
    git_hash="${OAG_GIT_HASH:-$(git -C "$project_root" rev-parse --short=7 HEAD 2>/dev/null || true)}"
    [[ -n $git_hash ]] && engine_args+=(-e "OAG_GIT_HASH=$git_hash")
    build_date="$(git -C "$project_root" log -1 --format=%cs HEAD 2>/dev/null || true)"
    [[ -n $build_date ]] && engine_args+=(-e "OAG_BUILD_DATE=$build_date")
    [[ -n ${OAG_VERSION_SUFFIX:-} ]] && engine_args+=(-e "OAG_VERSION_SUFFIX=$OAG_VERSION_SUFFIX")
    [[ -n ${OAG_RELEASE:-} ]] && engine_args+=(-e "OAG_RELEASE=$OAG_RELEASE")
    [[ -n ${CARGO_PROFILE_DIST_TRIM_PATHS:-} ]] && engine_args+=(-e "CARGO_PROFILE_DIST_TRIM_PATHS=$CARGO_PROFILE_DIST_TRIM_PATHS")
    # Always set, even empty: RUSTFLAGS replaces every config-file rustflags, so
    # a host-only `.cargo/config.toml` in the mounted checkout (a mold linker
    # the image does not have) cannot reach the container build.
    engine_args+=(-e "RUSTFLAGS=$rustflags")
    for kv in "${fast_env[@]}"; do engine_args+=(-e "$kv"); done
    [[ $engine == docker ]] && engine_args+=(--user "$(id -u):$(id -g)")
    # The icon step below runs the built binary in the same image.
    icon_args=(--rm -v "$project_root:/src" -w /src)
    [[ $engine == docker ]] && icon_args+=(--user "$(id -u):$(id -g)")

    "$engine" run "${engine_args[@]}" "$image" \
        bash -c 'ldd --version | head -1 && cargo build --profile dist -p oag-game --no-default-features --features extensions'
    binary="$container_target/dist/oag-game"
elif (( skip_build )); then
    native_target="$project_root/target${target_cpu:+/cpu-$target_cpu}"
    echo "skipped, using whatever is in $native_target/dist"
    binary="$native_target/dist/oag-game"
else
    # `target/cpu-<cpu>`, the directory `just build-cpu` uses; the two keep
    # separate `release` and `dist` outputs there.
    native_target="$project_root/target${target_cpu:+/cpu-$target_cpu}"
    (( fast )) && { command -v mold >/dev/null || die "--fast links with mold, which is not installed here"; }
    (( fast )) && native_target="$project_root/target/appimage-fast$target_suffix"
    env "${fast_env[@]}" CARGO_TARGET_DIR="$native_target" RUSTFLAGS="$rustflags" \
        cargo build --profile dist -p oag-game --no-default-features --features extensions --manifest-path "$project_root/Cargo.toml"
    binary="$native_target/dist/oag-game"
fi

[[ -x $binary ]] || die "$binary not found; run without --skip-build"

if [[ -z $out ]]; then
    (( container )) && suffix="-portable" || suffix=""
    suffix="$suffix$target_suffix"
    out="$work_dir/OpenAntiGrav-$arch${suffix}.AppImage"
fi

step "Assembling the AppDir"

rm -rf "$app_dir"
mkdir -p "$app_dir/usr/bin" \
         "$app_dir/usr/share/applications" \
         "$app_dir/usr/share/icons/hicolor/256x256/apps"

install -m 755 "$binary" "$app_dir/usr/bin/oag-game"
if (( strip_binary )); then
    # `[profile.release] debug = 1` is there for backtraces during development
    # and is about 60% of the binary. The profile stays as it is; the copy that
    # goes into the package loses its symbols.
    strip "$app_dir/usr/bin/oag-game"
fi

# The libraries AppRun offers a system that lacks them, one folder a set, see
# docs/tools/packaging.md#what-is-bundled. They come from where the binary was
# built, so they need no newer glibc than it does. `ldd` prints a preloaded
# library's path as the loader finds it, for the right architecture.
fallback="$app_dir/usr/lib/fallback"
mkdir -p "$fallback"
copy_libraries='set -euo pipefail; cd "$1"
while read -r folder names; do
    mkdir -p "$folder"
    for name in $names; do
        path="$(LD_PRELOAD="$name" ldd /bin/sh 2>/dev/null | awk -v n="$name" "\$1 == n { print \$3 }")"
        [[ -n $path ]] || { echo "no $name to put in the package" >&2; exit 1; }
        cat "$path" > "$folder/$name"
        chmod 755 "$folder/$name"
    done
done <<LIST
pipewire libpipewire-0.3.so.0
xkb libxkbcommon.so.0 libxkbcommon-x11.so.0 libxcb-xkb.so.1
x11 libXcursor.so.1 libXi.so.6 libXrender.so.1 libXfixes.so.3 libXext.so.6
LIST'
if (( container )); then
    "$engine" run "${icon_args[@]}" "$CONTAINER_IMAGE" \
        bash -c "$copy_libraries" _ "/src/${fallback#"$project_root"/}"
else
    bash -c "$copy_libraries" _ "$fallback"
fi

# The official mods ride inside the image, in `mods` beside the program, which
# `oag_mod::mods_search_path` reads through `current_exe` (ADR-0083 decision 5).
# A file shipped beside the AppImage would not reach a player who downloads the
# one file.
"$project_root/scripts/stage-official-mods.sh" "$app_dir/usr/bin/mods"

# Our licences and the third-party notices (FFmpeg's among them), readable with
# `--appimage-extract` and no game, as the tarball and the zip carry them.
doc="$app_dir/usr/share/licenses/openantigrav"
mkdir -p "$doc"
cp "$project_root/LICENSE-MIT" "$project_root/LICENSE-APACHE" "$doc/"
cp -r "$project_root/licences" "$doc/licences"

install -m 755 "$project_root/packaging/appimage/AppRun" "$app_dir/AppRun"
install -m 644 "$project_root/packaging/appimage/oag-game.desktop" \
    "$app_dir/oag-game.desktop"
install -m 644 "$app_dir/oag-game.desktop" \
    "$app_dir/usr/share/applications/oag-game.desktop"

# The same rasterizer `app/window.rs` uses for the live window icon, so the
# taskbar icon a packaged build installs and the one the window shows at
# startup can never drift apart the way the old hand-drawn chevron did. See
# `oag_game::icon` and docs/tools/packaging.md.
if (( container )); then
    # The binary was linked against the container's libpipewire, which a CI
    # runner (or any host without PipeWire) lacks: run it where it was built.
    # Both paths are under the mounted checkout, so the same relative paths
    # hold inside.
    "$engine" run "${icon_args[@]}" "$CONTAINER_IMAGE" \
        "/src/${binary#"$project_root"/}" --write-icon \
        "/src/${app_dir#"$project_root"/}/oag-game.png" --icon-size 256
else
    "$binary" --write-icon "$app_dir/oag-game.png" --icon-size 256
fi
install -m 644 "$app_dir/oag-game.png" \
    "$app_dir/usr/share/icons/hicolor/256x256/apps/oag-game.png"
# appimagetool takes .DirIcon as the thumbnail; a copy rather than a symlink so
# the squashfs holds the bytes whatever the reader does with links.
install -m 644 "$app_dir/oag-game.png" "$app_dir/.DirIcon"

if command -v desktop-file-validate >/dev/null 2>&1; then
    desktop-file-validate "$app_dir/oag-game.desktop" \
        || die "the desktop entry is not valid"
fi

step "Checking for leaked game content"

# scripts/check-leakage.py holds the one list of forbidden extensions, the same
# one `just audit-leakage` and CI use; a package must never carry game content.
python3 "$project_root/scripts/check-leakage.py" --dir "$app_dir" \
    || die "game content in the AppDir (see above)"
echo "OK: the AppDir is the engine and nothing else"

step "Runtime libraries"

# These come from the host on purpose. What the binary links is libc, libm,
# libgcc_s, libudev, libasound and libpipewire-0.3, every one of which is either
# part of the base system or host-owned - the device manager, the ALSA stack
# (mixer settings, PulseAudio/PipeWire's own ALSA plugin) and the PipeWire client
# library, which should be the one matching the running daemon. libpipewire is
# a hard link-time dependency rather than a dlopen, so the package carries a
# copy for a host that has none (above), as it does for the smaller windowing
# libraries winit opens at runtime. Vulkan and libX11 must come from the host,
# because a bundled loader cannot talk to the host's graphics driver. See
# docs/tools/packaging.md.
ldd "$app_dir/usr/bin/oag-game" | sed 's/^/  /'

floor="$(objdump -T "$app_dir/usr/bin/oag-game" \
    | grep -o 'GLIBC_[0-9.]*' | sort -u -V | tail -1)"
echo
echo "glibc floor: $floor"

# Only the *newest* symbol version referenced matters, and only if it is newer
# than what a portable build produces. Below that, saying nothing beats crying
# wolf on every build.
newest="$(printf '%s\n%s\n' "$PORTABLE_FLOOR" "${floor#GLIBC_}" | sort -V | tail -1)"
if [[ $newest == "$PORTABLE_FLOOR" ]]; then
    echo "  at or below the portable baseline ($PORTABLE_FLOOR, Debian bookworm):"
    echo "  this runs on anything that new or newer, the Deck included."
else
    warn "this build only runs on a machine whose glibc is at least ${floor#GLIBC_}.
  It is the glibc it was *linked against* that sets this, not anything in the
  code: the linker binds each libm symbol to the newest version the build host
  offers. A target with an older glibc fails at load with
  \"version \`$floor' not found\". Rebuild with --container to bring the floor
  down to $PORTABLE_FLOOR; docs/tools/packaging.md#glibc has the detail, and how
  to check the Deck's own version."
fi

step "Packing"

appimagetool="${APPIMAGETOOL:-$tools_dir/appimagetool-$arch.AppImage}"
if [[ ! -x $appimagetool ]]; then
    echo "downloading appimagetool into ${appimagetool%/*}"
    mkdir -p "${appimagetool%/*}"
    curl -fsSL -o "$appimagetool" "$APPIMAGETOOL_URL"
    chmod +x "$appimagetool"
fi

mkdir -p "$(dirname "$out")"
rm -f "$out"
# APPIMAGE_EXTRACT_AND_RUN because appimagetool is itself an AppImage and FUSE
# is not always available (a container, a sandbox, a machine without
# /dev/fuse). It costs one extraction and needs no kernel support.
APPIMAGE_EXTRACT_AND_RUN=1 ARCH="$arch" "$appimagetool" "$app_dir" "$out"

[[ -f $out ]] || die "appimagetool produced no file"
chmod +x "$out"

step "Done"

printf '%s\n' "$out"
du -h "$out" | cut -f1 | sed 's/^/  size: /'
echo "  glibc floor: $floor"
echo "  run it from anywhere; put a disc image beside it, or name one:"
echo "    $out path/to/pulse-psp-usa.chd"
