#!/usr/bin/env bash
# Builds the console converter's page into a folder: one channel at a time, so a release and a
# nightly converter stand side by side under one page. See docs/tools/web-converter.md.
#
#   scripts/build-web-converter.sh [release|nightly] [outdir]   # default: release, target/convert-3ds
#
# Needs what scripts/build-web.sh needs. OAG_BUILD_LABEL names the build on the page
# (default: `git describe`). OAG_PROGRAM_URL is where the matching 3DS program is offered; the
# page shows no link while it is empty.
set -euo pipefail
cd "$(dirname "$0")/.."

channel=${1:-release}
out=${2:-target/convert-3ds}
case "$channel" in
  release | nightly) ;;
  *) echo "channel must be release or nightly, not $channel" >&2; exit 1 ;;
esac
label=${OAG_BUILD_LABEL:-$(git describe --tags --always --dirty)}
version=$(sed -n 's/^pub const DATA_VERSION: &str = "\(.*\)";$/\1/p' ports/n3ds/pack/src/lib.rs)
[[ -n "$version" ]] || { echo "no DATA_VERSION in ports/n3ds/pack/src/lib.rs" >&2; exit 1; }

target=${CARGO_TARGET_DIR:-$PWD/ports/n3ds/target}
(cd ports/n3ds && CARGO_TARGET_DIR="$target" cargo build --release -p n3ds-web --target wasm32-unknown-unknown)

mkdir -p "$out/$channel/pkg"
cp ports/n3ds/web/site/{index.html,page.js,zip.js,style.css} "$out/"
cp ports/n3ds/web/site/worker.js web/avcodec.js "$out/$channel/"
wasm-bindgen --target web --no-typescript --out-dir "$out/$channel/pkg" \
  "$target/wasm32-unknown-unknown/release/n3ds_web.wasm"
wasm-opt -O "$out/$channel/pkg/n3ds_web_bg.wasm" -o "$out/$channel/pkg/n3ds_web_bg.wasm"
scripts/build-web-avcodec.sh "$out/$channel/pkg/oag_av.wasm"
printf '{"channel":"%s","build":"%s","dataVersion":"%s","program":"%s"}\n' \
  "$channel" "$label" "$version" "${OAG_PROGRAM_URL:-}" >"$out/$channel/info.json"
echo "$channel converter in $out/$channel"
