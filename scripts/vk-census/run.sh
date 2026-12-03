#!/bin/bash
# run.sh OUT_DIR BIN IMAGE DRIVE_SCRIPT [VAR=value ...]
# One headless `--drive` run of BIN under the census layer, cold: a fresh Mesa shader cache in
# OUT_DIR (set MESA_SHADER_CACHE_DIR in the environment to reuse one, for a warm run), a profile of
# its own in OUT_DIR, no display, no audio. Writes OUT_DIR/stderr (the layer's VKC lines and the
# load trace) and OUT_DIR/time. OUT_DIR is the caller's: use a directory under data/scratch.
set -u
out=$1; bin=$2; image=$3; drive=$4; shift 4
here=$(cd "$(dirname "$0")" && pwd)
build=$out/layer
mkdir -p "$out/profile" "$out/mesa" "$out/mods" "$build"
if [ ! -f "$build/libvk_census.so" ]; then
  gcc -shared -fPIC -O1 -o "$build/libvk_census.so" "$here/vk_census.c" -lpthread || exit 1
  cp "$here/VkLayer_oag_census.json" "$build/"
fi
env -u DISPLAY -u WAYLAND_DISPLAY \
  XDG_CONFIG_HOME="$out/profile/config" XDG_DATA_HOME="$out/profile/data" \
  XDG_STATE_HOME="$out/profile/state" XDG_CACHE_HOME="$out/profile/cache" \
  OAG_MODS="$out/mods" OAG_TRACKS="$out/profile/no-tracks" \
  MESA_SHADER_CACHE_DIR="${MESA_SHADER_CACHE_DIR:-$out/mesa}" \
  VK_ADD_LAYER_PATH="$build" VK_INSTANCE_LAYERS=VK_LAYER_OAG_census \
  DISABLE_MANGOHUD=1 DISABLE_VKBASALT=1 RUST_LOG=warn,oag=debug "$@" \
  /usr/bin/time -f "wall=%e user=%U sys=%S maxrss=%M" -o "$out/time" \
  "$bin" "$image" --no-audio --no-effects --no-intro --no-soundtrack --seed 7 \
  --drive "$drive" 2> "$out/stderr" > "$out/stdout"
