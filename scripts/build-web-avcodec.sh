#!/usr/bin/env bash
# Builds oag_av.wasm: FFmpeg's libavcodec and libavutil, unmodified, with the
# C shim crates/avcodec/shim/oag_av.c, as a WebAssembly module of its own that
# the web page loads on first use (web/avcodec.js; ADR-0107,
# docs/tools/web.md "Codecs").
#
#   scripts/build-web-avcodec.sh OUT.wasm
#
# The FFmpeg tarball is the one crates/avcodec/build.rs pins (its URL and
# SHA-256 are read from there). The C library is wasi-libc from the wasi-sdk
# release below, with its compiler-rt builtins, both checked by hash; the
# compiler is the host's clang with wasm-ld and llvm-ar. No Emscripten.
#
# OAG_FFMPEG_TARBALL   the tarball, instead of downloading it (hash still checked)
# OAG_FFMPEG_SOURCE_DIR an FFmpeg source tree of the player's own, unchecked and
#                      never cached: the LGPL's relinking (docs/tools/web.md)
# OAG_FFMPEG_CACHE_DIR keeps finished builds, keyed by every input
#                      (default target/web-avcodec/cache)
# OAG_WASI_DIR         where the sysroot and builtins are unpacked
#                      (default target/web-avcodec/wasi)
set -euo pipefail

cd "$(dirname "$0")/.."
out=${1:?usage: scripts/build-web-avcodec.sh OUT.wasm}
out=$(realpath -m "$out")
root=$PWD/target/web-avcodec
cache=${OAG_FFMPEG_CACHE_DIR:-$root/cache}
wasi=${OAG_WASI_DIR:-$root/wasi}
mkdir -p "$root/tmp" "$cache" "$wasi"
# configure's probe files; /tmp may be a small tmpfs.
export TMPDIR=$root/tmp

wasi_release=wasi-sdk-34
wasi_version=34.0
sysroot_sha=9d813544eeebe38b7b8f2244ed591de46b6db812c6dd1a257ff9f0d2a905a2be
builtins_sha=eee3e634dcf71aa22b1333391623cf5c9965a637dc428a27b1a858c026c587f1
wasi_url=https://github.com/WebAssembly/wasi-sdk/releases/download/$wasi_release

ffmpeg_url=$(sed -n 's/^ *const URL: &str = "\(.*\)";$/\1/p' crates/avcodec/build.rs)
ffmpeg_sha=$(sed -n 's/^ *const SHA256: &str = "\([0-9a-f]*\)";$/\1/p' crates/avcodec/build.rs)
[[ -n $ffmpeg_url && ${#ffmpeg_sha} == 64 ]] || { echo "could not read FFmpeg's pin from crates/avcodec/build.rs" >&2; exit 1; }

# The decoders the browser has no codec for: ATRAC3+ and Bink audio, the PS2's
# MPEG-2 and IPU pictures, HD's Bink pictures. H.264 is the browser's own
# (WebCodecs, web/movie.js). scripts/check-web-avcodec.mjs opens each by the
# name avcodec_find_decoder_by_name knows it by.
decoders=atrac3p,binkaudio_dct,binkaudio_rdft,mpeg2video,ipu,bink
configure_args=(
  --enable-cross-compile --target-os=none --arch=wasm32
  --disable-asm --disable-pthreads
  --disable-everything --disable-programs --disable-doc --disable-network
  --disable-autodetect --disable-avformat --disable-avfilter --disable-avdevice
  --disable-swscale --disable-swresample --disable-debug
  --enable-static --disable-shared
  "--enable-decoder=$decoders"
)
exports=(oag_av_strerror oag_av_open oag_av_send oag_av_receive_audio oag_av_open_video
  oag_av_send_video oag_av_flush oag_av_receive_video oag_av_close malloc free)

for tool in clang wasm-ld llvm-ar llvm-ranlib llvm-nm curl make tar; do
  command -v "$tool" >/dev/null || { echo "$tool is needed to build oag_av.wasm" >&2; exit 1; }
done

fetch() { # url sha256 file
  if [[ ! -f $3 ]] || ! echo "$2  $3" | sha256sum -c --status; then
    curl -fsSL -o "$3.part" "$1"
    mv "$3.part" "$3"
  fi
  echo "$2  $3" | sha256sum -c --status || { echo "$3 does not match its pinned SHA-256" >&2; exit 1; }
}

sysroot=$wasi/wasi-sysroot-$wasi_version
builtins=$wasi/libclang_rt-$wasi_version/wasm32-unknown-wasip1
if [[ ! -f $sysroot/lib/wasm32-wasip1/libc.a || ! -f $builtins/libclang_rt.builtins.a ]]; then
  fetch "$wasi_url/wasi-sysroot-$wasi_version.tar.gz" $sysroot_sha "$wasi/sysroot.tar.gz"
  fetch "$wasi_url/libclang_rt-$wasi_version.tar.gz" $builtins_sha "$wasi/builtins.tar.gz"
  # Only the one target's headers and libraries, of the 119 MB.
  tar xzf "$wasi/sysroot.tar.gz" -C "$wasi" \
    "wasi-sysroot-$wasi_version/include/wasm32-wasip1" "wasi-sysroot-$wasi_version/lib/wasm32-wasip1"
  tar xzf "$wasi/builtins.tar.gz" -C "$wasi" "libclang_rt-$wasi_version/wasm32-unknown-wasip1"
  rm -f "$wasi/sysroot.tar.gz" "$wasi/builtins.tar.gz"
fi
# clang looks for the builtins under its resource directory: one of our own,
# the host's headers beside the wasi-sdk builtins.
resource=$wasi/resource
mkdir -p "$resource/lib"
ln -sfn "$(clang -print-resource-dir)/include" "$resource/include"
ln -sfn "$builtins" "$resource/lib/wasm32-unknown-wasip1"
cc=(clang --target=wasm32-wasip1 "--sysroot=$sysroot" -resource-dir "$resource")

build_ffmpeg() { # source dist
  local work=$root/work
  rm -rf "$work" "$2"
  mkdir -p "$work"
  (cd "$work" && "$1/configure" --prefix="$2" --cc="${cc[*]}" --ar=llvm-ar --ranlib=llvm-ranlib \
    --nm=llvm-nm "${configure_args[@]}" >configure.log) \
    || { tail -30 "$work/configure.log" >&2; exit 1; }
  grep -q "^License: LGPL version 2.1 or later" "$work/configure.log" \
    || { echo "configure did not report an LGPL build" >&2; exit 1; }
  make -C "$work" -j"$(nproc)" install >"$work/make.log" 2>&1 || { tail -30 "$work/make.log" >&2; exit 1; }
  # The link is LGPL: no compiled source may say GPL in its header
  # (crates/avcodec/build.rs, refuse_gpl, does the same natively).
  local object
  while IFS= read -r object; do
    for ext in c S asm; do
      local file=$1/${object%.o}.$ext
      if [[ -f $file ]] && head -c 4000 "$file" | grep -q "GNU General Public"; then
        echo "$file is compiled into FFmpeg and its header says GPL" >&2
        exit 1
      fi
    done
  done < <(cd "$work" && find . -name '*.o' -not -path './src/*' | sed 's#^\./##')
}

if [[ -n ${OAG_FFMPEG_SOURCE_DIR:-} ]]; then
  dist=$root/own-dist
  build_ffmpeg "$(realpath "$OAG_FFMPEG_SOURCE_DIR")" "$dist"
else
  key=$( { echo "$ffmpeg_sha $wasi_release $(clang --version | head -1)"; printf '%s\n' "${configure_args[@]}"; } \
    | sha256sum | cut -c1-16)
  dist=$cache/ffmpeg-web-$key
  if [[ ! -f $dist/lib/libavcodec.a ]]; then
    tarball=${OAG_FFMPEG_TARBALL:-$root/$(basename "$ffmpeg_url")}
    fetch "$ffmpeg_url" "$ffmpeg_sha" "$tarball"
    src=$root/src
    rm -rf "$src" && mkdir -p "$src"
    tar xJf "$tarball" -C "$src" --strip-components=1
    build_ffmpeg "$src" "$dist.tmp$$"
    rm -rf "$dist" && mv "$dist.tmp$$" "$dist"
  fi
fi

link=(-O3 -mexec-model=reactor -Wl,--gc-sections -Wl,--strip-all)
for name in "${exports[@]}"; do link+=("-Wl,--export=$name"); done
mkdir -p "$(dirname "$out")"
# libavutil calls clock(), which wasi-libc keeps behind this emulation library.
"${cc[@]}" "${link[@]}" -I "$dist/include" crates/avcodec/shim/oag_av.c \
  "$dist/lib/libavcodec.a" "$dist/lib/libavutil.a" -lwasi-emulated-process-clocks -o "$out.part"
node scripts/check-web-avcodec.mjs "$out.part"
mv "$out.part" "$out"
echo "oag_av.wasm: $(stat -c%s "$out") bytes, $(gzip -9c "$out" | wc -c) gzipped -> $out"
