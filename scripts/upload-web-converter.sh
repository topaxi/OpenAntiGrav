#!/usr/bin/env bash
# Uploads one channel of the console converter (scripts/build-web-converter.sh) to the asset
# bucket, under convert-3ds/<channel>/, where the website's middleware reads it
# (docs/tools/web-converter.md, "Publishing").
#
#   scripts/upload-web-converter.sh <dir> <release|nightly> <bucket>
#
# Needs `wrangler` (OAG_WRANGLER overrides the command) logged in or CLOUDFLARE_API_TOKEN and
# CLOUDFLARE_ACCOUNT_ID in the environment, as scripts/upload-web-modules.sh. info.json goes up
# last, so it never names a folder that is not there.
set -euo pipefail

[[ $# -eq 3 ]] || { echo "usage: upload-web-converter.sh <dir> <release|nightly> <bucket>" >&2; exit 2; }
dir=$1 channel=$2 bucket=$3
case "$channel" in
  release | nightly) ;;
  *) echo "channel must be release or nightly, not $channel" >&2; exit 1 ;;
esac
wrangler=${OAG_WRANGLER:-wrangler}
info=$dir/$channel/info.json
[[ -f $info ]] || { echo "no $info" >&2; exit 1; }
worker=$(sed -n 's/.*"worker":"\([0-9a-f]\{16\}\)\/worker\.js".*/\1/p' "$info")
[[ -n $worker && -f $dir/$channel/$worker/worker.js ]] || { echo "$info names no folder that is here" >&2; exit 1; }

put() {
  local file=$1 key=$2 type=$3 cache=$4
  echo "upload $key ($(stat -c %s "$file") bytes)"
  if ! out=$($wrangler r2 object put "$bucket/$key" --remote --file "$file" \
    --content-type "$type" --cache-control "$cache" 2>&1); then
    echo "$out"
    echo "::error::uploading $key to R2 bucket $bucket failed"
    exit 1
  fi
}

while IFS= read -r file; do
  case "$file" in
    *.js) type=text/javascript ;;
    *.wasm) type=application/wasm ;;
    *) echo "::error::no content type for $file"; exit 1 ;;
  esac
  put "$dir/$channel/$file" "convert-3ds/$channel/$file" "$type" "public, max-age=31536000, immutable"
done < <(cd "$dir/$channel" && find "$worker" -type f | LC_ALL=C sort)
put "$info" "convert-3ds/$channel/info.json" application/json "public, max-age=60"
