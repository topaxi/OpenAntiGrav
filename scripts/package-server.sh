#!/usr/bin/env bash
#
# Builds `oag-server-<version>-linux-x86_64.tar.gz` for self-hosters: the static server
# binary, the official mods, the licences and packaging/server/README.md
# (docs/tools/releases.md, "The server archive"). release.yml runs it.
#
# Usage: scripts/package-server.sh <version> <out-dir>
#
# The build string the binary reports comes from OAG_GIT_HASH and OAG_VERSION_SUFFIX, or
# from git and nothing (crates/net/build.rs). Needs what build-server-portable.sh's `musl`
# mode needs.

set -euo pipefail

version="${1:?usage: package-server.sh <version> <out-dir>}"
out="${2:?usage: package-server.sh <version> <out-dir>}"
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
mkdir -p "$out"
out="$(cd "$out" && pwd)"
cd "$root"

# shellcheck source=scripts/oag-tmp.sh
. scripts/oag-tmp.sh
tmp=$(mktemp -d -p "$(oag_tmp_root)")
trap 'rm -rf "$tmp"' EXIT

name="oag-server-${version}-linux-x86_64"
stage="$tmp/$name"
mkdir -p "$stage"
scripts/build-server-portable.sh musl "$stage/oag-server"
scripts/stage-official-mods.sh "$stage/mods"
cp LICENSE-MIT LICENSE-APACHE packaging/server/README.md "$stage/"
cp -r licences "$stage/licences"
# The static binary holds musl, whose licence asks for its notice; zig ships the text.
zig_lib=$(zig env | sed -nE 's/.*lib_dir"?[ :=]+"([^"]+)".*/\1/p' | head -1)
cp "${zig_lib:?zig env names no lib_dir}/libc/musl/COPYRIGHT" "$stage/licences/musl-COPYRIGHT.txt"
tar -C "$tmp" -czf "$out/$name.tar.gz" "$name"
echo "wrote $out/$name.tar.gz"
