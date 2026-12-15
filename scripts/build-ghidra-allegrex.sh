#!/usr/bin/env bash
#
# Builds the Allegrex processor module for the installed Ghidra.
#
# Stock Ghidra has no PSP VFPU support and silently mis-decodes vector
# instructions as nonexistent 64-bit MIPS III ones. See
# docs/psp/allegrex-vfpu.md for why that is worse than it sounds.
#
# Building from source rather than downloading a release is deliberate:
# Ghidra matches an extension's declared version against its own exactly, and
# upstream publishes no build for every point release. Ghidra's own
# buildExtension.gradle stamps the version from the installation being built
# against, so a source build always declares the right one.
#
# --ref defaults to a pinned commit that has been built against Ghidra 12.2. It must not be older
# than upstream's 7ec7419: before that a PSP import silently loaded with no relocations applied
# whenever ghidra-emotionengine-reloaded was installed too (docs/ghidra/workflow.md, "Why a PSP
# import silently loses every relocation").
#
# Usage:
#   scripts/build-ghidra-allegrex.sh [--ref <git-ref>] [--clean]
#
# Environment:
#   GHIDRA_INSTALL_DIR   Ghidra root. Default: /opt/ghidra
#   GHIDRA_JAVA_HOME   JDK home. Default: the oldest installed one this Ghidra accepts.

set -euo pipefail

REPO_URL="https://github.com/kotcrab/ghidra-allegrex.git"
GHIDRA_INSTALL_DIR="${GHIDRA_INSTALL_DIR:-/opt/ghidra}"

BASE_COMMIT="4e46aa1"

project_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
checkout_dir="$project_root/data/tools/ghidra-allegrex"
output_dir="$project_root/data/tools"

ref="$BASE_COMMIT"
clean=0

while [[ $# -gt 0 ]]; do
    case "$1" in
        --ref)   ref="${2:?--ref needs a value}"; shift 2 ;;
        --clean) clean=1; shift ;;
        # Print the header comment block, however long it happens to be.
        -h|--help) awk 'NR>2 && /^#/ {sub(/^# ?/,""); print; next} NR>2 {exit}' \
                       "${BASH_SOURCE[0]}"; exit 0 ;;
        *) echo "unknown argument: $1" >&2; exit 2 ;;
    esac
done

die() { echo "error: $*" >&2; exit 1; }
step() { printf '\n\033[1m==> %s\033[0m\n' "$*"; }

step "Checking Ghidra installation"

[[ -d $GHIDRA_INSTALL_DIR ]] \
    || die "GHIDRA_INSTALL_DIR=$GHIDRA_INSTALL_DIR does not exist. Install Ghidra, or set GHIDRA_INSTALL_DIR."

build_support="$GHIDRA_INSTALL_DIR/support/buildExtension.gradle"
[[ -f $build_support ]] \
    || die "$build_support not found. Is GHIDRA_INSTALL_DIR really a Ghidra root?"

app_props="$GHIDRA_INSTALL_DIR/Ghidra/application.properties"
[[ -f $app_props ]] || die "$app_props not found."

# Properties files here use CRLF, so strip carriage returns before comparing.
ghidra_version="$(sed -n 's/^application\.version=//p' "$app_props" | tr -d '\r[:space:]')"
[[ -n $ghidra_version ]] || die "could not read application.version from $app_props"
echo "Ghidra $ghidra_version at $GHIDRA_INSTALL_DIR"

step "Locating a JDK"

# shellcheck source=scripts/ghidra-java.sh
source "$project_root/scripts/ghidra-java.sh"
java_home="$(ghidra_java_home "$app_props")" || exit 1

"$java_home/bin/java" -version 2>&1 | head -1

step "Fetching ghidra-allegrex ($ref)"

if [[ $clean -eq 1 && -d $checkout_dir ]]; then
    echo "removing $checkout_dir"
    rm -rf "$checkout_dir"
fi

if [[ -d $checkout_dir/.git ]]; then
    git -C "$checkout_dir" fetch --tags --prune origin
else
    mkdir -p "$(dirname "$checkout_dir")"
    git clone "$REPO_URL" "$checkout_dir"
fi

# Resolve the ref locally so a branch name and a tag both work, and so the
# build is reproducible from the printed commit.
if git -C "$checkout_dir" rev-parse --verify --quiet "origin/$ref" >/dev/null; then
    git -C "$checkout_dir" checkout --quiet --force --detach "origin/$ref"
else
    git -C "$checkout_dir" checkout --quiet --force --detach "$ref"
fi
git -C "$checkout_dir" clean -qfd

echo "at $(git -C "$checkout_dir" rev-parse --short HEAD) ($(git -C "$checkout_dir" log -1 --format=%cs))"

step "Building with the JDK found above"

# Upstream asks Gradle for a toolchain of exactly one Java release. Any newer compiler can target
# that release, so ask for the bytecode level instead.
sed -i -E 's/^( *)jvmToolchain\(([0-9]+)\)$/\1compilerOptions { jvmTarget = org.jetbrains.kotlin.gradle.dsl.JvmTarget.fromTarget("\2") }/' \
    "$checkout_dir/build.gradle"
! grep -q jvmToolchain "$checkout_dir/build.gradle" \
    || die "could not replace the jvmToolchain line in $checkout_dir/build.gradle"

# The system Gradle when there is one: a wrapper pins a version that may refuse a newer JDK.
gradle="$(command -v gradle || echo "$checkout_dir/gradlew")"

# GHIDRA_INSTALL_DIR is what build.gradle reads to locate buildExtension.gradle,
# which is also what stamps the extension version.
env -u JAVA_TOOL_OPTIONS \
    JAVA_HOME="$java_home" \
    GHIDRA_INSTALL_DIR="$GHIDRA_INSTALL_DIR" \
    "$gradle" \
        --project-dir "$checkout_dir" \
        --no-daemon \
        buildExtension

step "Verifying output"

zip_path="$(find "$checkout_dir/dist" -name '*ghidra-allegrex.zip' -newermt '-1 hour' | sort | tail -1)"
[[ -n $zip_path && -f $zip_path ]] || die "build reported success but produced no zip in $checkout_dir/dist"

# The whole point of building from source is that the declared version matches.
# Check it rather than assume it: a mismatch means Ghidra will silently refuse
# to load the extension.
declared="$(unzip -p "$zip_path" '*/extension.properties' 2>/dev/null \
    | sed -n 's/^version=//p' | head -1 | tr -d '\r[:space:]')"
[[ -n $declared ]] || die "no version found in the extension.properties inside $zip_path"

if [[ $declared != "$ghidra_version" ]]; then
    die "built extension declares version '$declared' but Ghidra is '$ghidra_version'.
   Ghidra will refuse to load it. This should not happen with a source build."
fi

mkdir -p "$output_dir"
final="$output_dir/$(basename "$zip_path")"
cp -f "$zip_path" "$final"

step "Done"

cat <<EOF
Extension: $final
Declares:  version=$declared  (matches Ghidra $ghidra_version)
Built from: $(git -C "$checkout_dir" rev-parse --short HEAD)

Install it:
  1. Ghidra: File > Install Extensions > + > select the zip above
  2. Restart Ghidra
  3. Re-import BOOT.BIN. The processor language is fixed at import time, so
     re-analysing the existing program will not pick up Allegrex.
       - choose the Allegrex language, or the PSP loader if offered
       - set the image base to the module's runtime address (read it from
         PPSSPP rather than assuming 0x08804000)

See docs/psp/allegrex-vfpu.md.
EOF
