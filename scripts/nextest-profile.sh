#!/usr/bin/env bash
# Nextest setup script (.config/nextest.toml): points every test at a settings and log folder of
# its run's own, so a game or server a test starts never touches the player's.
set -euo pipefail

root="${CARGO_TARGET_DIR:-$PWD/target}/test-profile"
[[ $root == /* ]] || root="$PWD/$root"
run="$root/${NEXTEST_RUN_ID:-$$}"
mkdir -p "$run/config" "$run/state" "$run/data"
# Profiles of earlier runs; one of a run still going is younger than a day.
find "$root" -mindepth 1 -maxdepth 1 -type d -mmin +1440 -exec rm -rf {} +
{
    echo "XDG_CONFIG_HOME=$run/config"
    echo "XDG_STATE_HOME=$run/state"
    echo "XDG_DATA_HOME=$run/data"
} >> "$NEXTEST_ENV"
