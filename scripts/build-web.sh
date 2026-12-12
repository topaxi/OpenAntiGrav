#!/usr/bin/env bash
# Builds the browser version into target/web/dist: the page in web/, the
# wasm-bindgen glue and the optimised module. See docs/tools/web.md.
#
#   scripts/build-web.sh            # the `dist` profile (fat LTO) + wasm-opt -O
#   scripts/build-web.sh --dev      # a debug build, no wasm-opt: quick to iterate
#   scripts/build-web.sh --serve    # ... then serve dist on 127.0.0.1:8000
#                                   # with the COOP/COEP headers threads need
#   scripts/build-web.sh --check    # `cargo check` of the module with the same
#                                   # flags, a trial staging of the page and a
#                                   # trial packing of the official mods, nothing
#                                   # written to dist (`just check-web`)
#
# OAG_WEB_ASSET_ORIGIN=https://host (no path) makes the page fetch its .wasm
# modules from that origin, under the same pkg/<hash>/ path, instead of from
# beside the script: pages.yml sets it and uploads them there with
# scripts/upload-web-modules.sh (docs/tools/web.md, "Hosting").
#
# The official mods (the assets/mods/official submodule, which a build needs
# checked out) go beside the module, in pkg/<hash>/mods/.
#
# The module is threaded (docs/tools/web.md, "Threads"): built with a pinned
# nightly, `-Z build-std` and the atomics target feature, which the prebuilt
# std is not compiled with. Needs that toolchain with `rust-src` and the
# wasm32-unknown-unknown target, `wasm-bindgen` matching the crate version in
# Cargo.lock, and `wasm-opt` (binaryen) unless --dev. The rest of the
# workspace keeps the pinned stable toolchain.
set -euo pipefail

cd "$(dirname "$0")/.."
profile=dist
serve=
check=
port=${OAG_WEB_PORT:-8000}
for arg in "$@"; do
  case $arg in
    --dev) profile=dev ;;
    --serve) serve=1 ;;
    --check) check=1 ;;
    *) echo "unknown argument: $arg" >&2; exit 2 ;;
  esac
done

# The nightly the threaded module is built with; pages.yml installs the same.
toolchain=${OAG_WEB_TOOLCHAIN:-nightly-2026-10-08}
# A target directory of its own: these flags rebuild std and every crate, and
# sharing `target/` would throw the stable build's artifacts away each time.
target_dir=${CARGO_TARGET_DIR:-target}/web-threads
out=target/web/dist
if [[ -n $check ]]; then
  want=
else
  want=$(awk '/^name = "wasm-bindgen"$/ { getline; gsub(/"/, "", $3); print $3; exit }' Cargo.lock)
fi
have=$(wasm-bindgen --version 2>/dev/null | awk '{ print $2 }')
if [[ -n $want && "$have" != "$want" ]]; then
  echo "wasm-bindgen $want is needed (found: ${have:-none}): cargo install wasm-bindgen-cli --version $want" >&2
  exit 1
fi

if ! rustup run "$toolchain" rustc --version >/dev/null 2>&1; then
  echo "the $toolchain toolchain is needed: rustup toolchain install $toolchain --component rust-src --target wasm32-unknown-unknown" >&2
  exit 1
fi
# Shared, imported memory up to wasm32's whole 4 GiB, and the TLS exports
# wasm-bindgen sets each thread up with. rustc does not pass these for the
# atomics feature alone (nightly-2026-10-08 linked an unshared memory).
# The page's thread runs on the linker's stack, 1 MiB unless told otherwise;
# this is a native main thread's 8 MiB. The boot's call chain is over 1 MiB in
# the `dist` build, and an overflow runs below address 0 and traps as "memory
# access out of bounds" (docs/tools/web.md, "The page's stack").
stack_size=8388608
link=""
for arg in --shared-memory --import-memory --max-memory=4294967296 -zstack-size=$stack_size \
  --export=__wasm_init_tls --export=__tls_size --export=__tls_align --export=__tls_base; do
  link+=" -C link-arg=$arg"
done
# OAG_WEB_FAULT_TEST=1 adds the module's `fault_test` hook, which raises each
# failure the page reports on demand (docs/tools/web.md, "Troubleshooting").
# Never set in pages.yml: a published module has no such export.
features=web
[[ -n ${OAG_WEB_FAULT_TEST:-} ]] && features+=,fault-test
rustflags="-C target-feature=+atomics,+bulk-memory,+mutable-globals $link"
# The page's own files into `$1` (the future pkg/<hash>/), beside the module.
# Every one but index.html lives there: a host may not honour a per-file
# `no-cache` (docs/tools/web.md, "Hosting"), and a kept main.js runs the previous
# deploy's module.
stage_page() {
  cp web/*.js web/*.css "$1/"
  sed -i 's#"\./pkg/oag_web\.js"#"./oag_web.js"#' "$1/main.js"
  sed -i 's#"\./pkg/oag_av\.wasm"#"./oag_av.wasm"#' "$1/avcodec.js"
  # A hosted build serves the .wasm modules from another origin (a bucket,
  # docs/tools/web.md, "Hosting"); unset, they load from beside the script.
  if [[ -n ${OAG_WEB_ASSET_ORIGIN:-} ]]; then
    for js in main.js avcodec.js; do
      sed -i "s#^const ASSET_ORIGIN = \"\";#const ASSET_ORIGIN = \"${OAG_WEB_ASSET_ORIGIN%/}\";#" "$1/$js"
      grep -q "^const ASSET_ORIGIN = \"${OAG_WEB_ASSET_ORIGIN%/}\";" "$1/$js" || { echo "$js: ASSET_ORIGIN not written" >&2; exit 1; }
    done
  fi
}
# index.html, the one page file that keeps its name, into `$1`, naming pkg/`$2`/;
# `$3` is the build label under the picker.
stage_index() {
  sed -e "s#href=\"style\.css\"#href=\"pkg/$2/style.css\"#" \
    -e "s#src=\"main\.js\"#src=\"pkg/$2/main.js\"#" \
    -e "s#<span id=\"build\" \(.*\)>unbuilt</span>#<span id=\"build\" \1>$3</span>#" \
    web/index.html > "$1/index.html"
  grep -q ">$3</span>" "$1/index.html" || { echo "index.html build label not written" >&2; exit 1; }
}

if [[ -n $check ]]; then
  # The page staged as a build stages it, with empty stand-ins for what the build
  # makes, so a reference the staging breaks fails here and not on a deploy.
  trial=$target_dir/page-check
  rm -rf "$trial"
  mkdir -p "$trial/pkg/0000000000000000"
  touch "$trial/pkg/0000000000000000/"{oag_web.js,oag_web_bg.wasm,oag_web_bg.named.wasm,oag_av.wasm}
  stage_page "$trial/pkg/0000000000000000"
  stage_index "$trial" 0000000000000000 check
  python3 scripts/check-web-page.py "$trial"
  # Both feature sets: the published module and the fault-test one.
  for features in web web,fault-test; do
    CARGO_TARGET_DIR=$target_dir RUSTFLAGS=$rustflags \
      cargo "+$toolchain" check -Z build-std=std,panic_abort \
      --target wasm32-unknown-unknown -p oag-game --no-default-features \
      --example oag_web --features "$features"
  done
  python3 scripts/pack-web-mods.py --check
  exit 0
fi
CARGO_TARGET_DIR=$target_dir \
  RUSTFLAGS=$rustflags \
  cargo "+$toolchain" build -Z build-std=std,panic_abort \
  --target wasm32-unknown-unknown --profile "$profile" \
  -p oag-game --no-default-features --example oag_web --features "$features"
dir=$profile
[[ $profile == dev ]] && dir=debug
wasm="$target_dir/wasm32-unknown-unknown/$dir/examples/oag_web.wasm"

rm -rf "$out"
mkdir -p "$out/pkg"
wasm-bindgen --target web --no-typescript --out-dir "$out/pkg" "$wasm"
# wasm-bindgen only emits thread support for a module on shared memory; a
# build that lost the atomics flags would boot and then fail on its first
# worker, so it fails here instead.
grep -q thread_stack_size "$out/pkg/oag_web.js" || { echo "the module has no shared memory: the threads flags did not apply" >&2; exit 1; }
# The stack the module was linked with, and no frame a large share of it.
python3 scripts/check-wasm-stack.py "$out/pkg/oag_web_bg.wasm" --stack "$stack_size"
# Every lock wait on the page's thread reports instead of blocking: Firefox
# lets the page's thread wait on a lock and freezes the tab there, where
# Chromium traps (docs/tools/web.md, "The page's thread may not wait").
python3 scripts/web-page-wait-guard.py "$out/pkg/oag_web_bg.wasm" --stack "$stack_size" \
  --names "$out/pkg/page-waits.txt"
# Two modules from the one build: oag_web_bg.wasm, names stripped, the one a
# page loads; oag_web_bg.named.wasm, the same code with its function names
# kept, which the page loads for `?profile=1` or `?debug=1` (a profiler's and a
# report's frames then read as Rust names; docs/tools/web.md, "Troubleshooting").
# OAG_WEB_NO_OPT=1 (and --dev) skip wasm-opt, so both keep their names.
named="$out/pkg/oag_web_bg.named.wasm"
if [[ $profile != dev && -z ${OAG_WEB_NO_OPT:-} ]]; then
  # The `dist` profile's own goal (docs/tools/packaging.md), for the module:
  # wasm-bindgen's output is not size-optimised, and binaryen's -O pass takes a
  # few percent more off after LLVM's. Bulk memory and the other post-MVP
  # features rustc already emits are enabled so binaryen keeps them. `-g`
  # keeps the name section, and nothing else differs between the two.
  binaryen=(--enable-threads --enable-bulk-memory --enable-nontrapping-float-to-int
    --enable-sign-ext --enable-mutable-globals --enable-reference-types --enable-multivalue)
  wasm-opt -O -g "${binaryen[@]}" -o "$named" "$out/pkg/oag_web_bg.wasm"
  wasm-opt -O "${binaryen[@]}" -o "$out/pkg/oag_web_bg.wasm" "$out/pkg/oag_web_bg.wasm"
else
  cp "$out/pkg/oag_web_bg.wasm" "$named"
fi
# FFmpeg's decoders the browser lacks, a module of their own the page loads on
# first use (web/avcodec.js; ADR-0107). Kept apart from the game's module so a
# player can relink it (docs/tools/web.md, "Codecs").
scripts/build-web-avcodec.sh "$out/pkg/oag_av.wasm"
# The official mods, one zip each, which the page hands the module before it boots.
python3 scripts/pack-web-mods.py "$out/pkg/mods"
# The module, its glue, the mods and the page's own files go under a directory
# named for their content, so a host may cache them forever (`_headers`) and a
# deploy never pairs a new page file with an old module or old mods: index.html
# is rewritten to name it.
stage_page "$out/pkg"
hash=$(find "$out/pkg" -type f | LC_ALL=C sort | xargs cat | sha256sum | cut -c1-16)
mv "$out/pkg" "$out/$hash" && mkdir "$out/pkg" && mv "$out/$hash" "$out/pkg/$hash"
# The commit and its date under the picker, as the native launcher shows them. Same
# sources and order as crates/net/build.rs: OAG_GIT_HASH, then git; OAG_BUILD_DATE,
# then SOURCE_DATE_EPOCH, then the commit's date.
build_hash=${OAG_GIT_HASH:-$(git rev-parse --short=7 HEAD 2>/dev/null || echo unknown)}
if [[ -v OAG_BUILD_DATE ]]; then build_date=$OAG_BUILD_DATE
elif [[ -n ${SOURCE_DATE_EPOCH:-} ]]; then build_date=$(date -u -d "@$SOURCE_DATE_EPOCH" +%F)
else build_date=$(git log -1 --format=%cs HEAD 2>/dev/null || true)
fi
build_label=$(echo "$build_hash $build_date" | xargs)
cp web/_headers "$out/"
stage_index "$out" "$hash" "$build_label"
python3 scripts/check-web-page.py "$out"
# The TOML Schemas every project file names in its [toml-schema] header, served at
# /mods/schemas/v<N>/<kind>.tosd (docs/formats/toml-schema.md).
scripts/stage-schemas.sh "$out"
# The same notices every other release artifact carries (release.yml).
cp LICENSE-MIT LICENSE-APACHE "$out/"
cp -r licences "$out/licences"
python3 scripts/check-leakage.py --dir "$out"
ls -la "$out" "$out/pkg/$hash" "$out/pkg/$hash/mods"

if [[ -n $serve ]]; then
  exec python3 scripts/serve-web.py --dir "$out" --port "$port"
fi
