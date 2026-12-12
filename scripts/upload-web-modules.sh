#!/usr/bin/env bash
# Moves a staged web folder's .wasm modules out of the folder and into the R2
# bucket that serves them, under the same pkg/<hash>/ key they have in the
# folder. The page names that bucket's origin (build-web.sh,
# OAG_WEB_ASSET_ORIGIN), so what is left in the folder is what Cloudflare Pages
# can take: it refuses a file over 25 MiB. docs/tools/web.md, "Hosting".
#
#   scripts/upload-web-modules.sh <dist> <bucket> <origin>
#
# Needs `wrangler` (OAG_WRANGLER overrides the command) logged in (OAuth) or CLOUDFLARE_API_TOKEN and
# CLOUDFLARE_ACCOUNT_ID in the environment; the token needs "Workers R2
# Storage: Edit" on the account. Each object gets `application/wasm` (a browser
# compiles while it streams only for that type) and a year-long immutable
# cache: the key holds the content hash. Afterwards each object is fetched back
# from <origin> with an Origin header, and its type, CORS and cache checked.
# OAG_WEB_CORS_ORIGIN (default https://play.oag.topaxi.com) is that header.
set -euo pipefail

[[ $# -eq 3 ]] || { echo "usage: upload-web-modules.sh <dist> <bucket> <origin>" >&2; exit 2; }
dist=$1 bucket=$2 origin=${3%/}
cors_origin=${OAG_WEB_CORS_ORIGIN:-https://play.oag.topaxi.com}
cap=26214400
wrangler=${OAG_WRANGLER:-wrangler}

modules=$(cd "$dist" && find pkg -type f -name '*.wasm' | LC_ALL=C sort)
[[ -n $modules ]] || { echo "no .wasm module under $dist/pkg" >&2; exit 1; }

for key in $modules; do
  echo "upload $key ($(stat -c %s "$dist/$key") bytes)"
  if ! out=$($wrangler r2 object put "$bucket/$key" --remote --file "$dist/$key" \
    --content-type application/wasm \
    --cache-control "public, max-age=31536000, immutable" 2>&1); then
    echo "$out"
    echo "::error::uploading $key to R2 bucket $bucket failed; if the message above is an authentication or permission error, CLOUDFLARE_API_TOKEN lacks 'Workers R2 Storage: Edit' (account scope) for this bucket"
    exit 1
  fi
done

for key in $modules; do
  head=$(curl -sSI -H "Origin: $cors_origin" "$origin/$key") || { echo "::error::HEAD $origin/$key failed"; exit 1; }
  want=$(stat -c %s "$dist/$key")
  echo "$head" | tr -d '\r' | awk -v key="$key" -v want="$want" -v co="$cors_origin" '
    BEGIN { IGNORECASE = 1 }
    /^HTTP\// { status = $2 }
    /^content-type:/ { type = $2 }
    /^content-length:/ { len = $2 }
    /^access-control-allow-origin:/ { acao = $2 }
    /^cache-control:/ { cache = $0 }
    END {
      bad = ""
      if (status != 200) bad = bad " status=" status
      if (type != "application/wasm") bad = bad " content-type=" type
      if (acao != co && acao != "*") bad = bad " access-control-allow-origin=" acao
      if (cache !~ /immutable/) bad = bad " cache-control=" cache
      if (len != want) bad = bad " length=" len "!=" want
      if (bad != "") { print "::error::" key ":" bad; exit 1 }
      print "ok " key
    }'
done

for key in $modules; do rm -f "$dist/$key"; done
over=$(find "$dist" -type f -size +${cap}c)
if [[ -n $over ]]; then
  echo "::error::over Cloudflare Pages' 25 MiB file cap:"
  ls -l $over
  exit 1
fi
