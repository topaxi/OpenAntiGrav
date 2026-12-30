#!/usr/bin/env bash
# Builds what the website's converter page loads: the worker, the module and FFmpeg's module,
# one channel at a time, so a release and a nightly converter stand side by side. The folder is
# served as /convert-3ds/ (docs/tools/web-converter.md).
#
#   scripts/build-web-converter.sh [release|nightly] [outdir]   # default: release, target/convert-3ds
#
# Needs what scripts/build-web.sh needs. OAG_BUILD_LABEL names the build on the page
# (default: `git describe`). OAG_PROGRAM_URL is where the matching 3DS program is offered; the
# page shows no link while it is empty. The page itself is in the website repository;
# ports/n3ds/web/site/index.html is a bare page for trying the worker.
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

# Everything but info.json sits in a folder named after its content, so it can be cached for
# good; info.json says which folder is current.
stage=$out/$channel/next
rm -rf "$stage"
mkdir -p "$stage/pkg"
cp ports/n3ds/web/site/worker.js web/avcodec.js "$stage/"
wasm-bindgen --target web --no-typescript --out-dir "$stage/pkg" \
  "$target/wasm32-unknown-unknown/release/n3ds_web.wasm"
wasm-opt -O "$stage/pkg/n3ds_web_bg.wasm" -o "$stage/pkg/n3ds_web_bg.wasm"
scripts/build-web-avcodec.sh "$stage/pkg/oag_av.wasm"
hash=$(cd "$stage" && find . -type f | LC_ALL=C sort | xargs sha256sum | sha256sum | cut -c1-16)
rm -rf "${out:?}/$channel/$hash"
mv "$stage" "$out/$channel/$hash"
printf '{"protocol":1,"channel":"%s","build":"%s","dataVersion":"%s","program":"%s","worker":"%s/worker.js"}\n' \
  "$channel" "$label" "$version" "${OAG_PROGRAM_URL:-}" "$hash" >"$out/$channel/info.json"
echo "$channel converter in $out/$channel ($hash)"
