#!/usr/bin/env bash
# The Windows exe must be a window program (PE subsystem 2), so a double-click opens no console.
# Builds oag-game for the MinGW target and reads its header. Not in the gate: it links a full
# Windows build. Usage: scripts/check-windows-subsystem.sh [cargo profile, default quick]
set -euo pipefail
profile="${1:-quick}"
cargo build --profile "$profile" --target x86_64-pc-windows-gnu -p oag-game --bin oag-game
exe="target/x86_64-pc-windows-gnu/$profile/oag-game.exe"
subsystem=$(x86_64-w64-mingw32-objdump -p "$exe" | awk '/^Subsystem/ {print $2}')
echo "PE subsystem: $subsystem (2 = window, 3 = console)"
[ "$subsystem" = "00000002" ] || [ "$subsystem" = "2" ]
