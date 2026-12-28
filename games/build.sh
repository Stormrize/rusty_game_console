#!/usr/bin/env bash
# Builds every game and stages an SD-card-ready tree in `games/dist/`.
#
# Usage:
#   ./build.sh          # release build (what you copy to the SD card)
#   ./build.sh --debug  # faster compile, larger modules
set -euo pipefail

cd "$(dirname "$0")"

profile="release"
if [[ "${1:-}" == "--debug" ]]; then
    profile="debug"
fi

if [[ "$profile" == "release" ]]; then
    cargo build --workspace --release
else
    cargo build --workspace
fi

target_dir="target/wasm32-unknown-unknown/$profile"
dist="dist"
max_bytes=65536 # firmware loader limit (MAX_WASM_BYTES)

rm -rf "$dist"
mkdir -p "$dist"

echo
found=0
for manifest in */manifest.json; do
    game="$(dirname "$manifest")"
    wasm_name="$(sed -n 's/.*"wasm"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' "$manifest")"
    wasm_name="${wasm_name:-$game.wasm}"
    wasm="$target_dir/$game.wasm"

    if [[ ! -f "$wasm" ]]; then
        echo "error: $wasm not found" >&2
        exit 1
    fi

    size="$(stat -c%s "$wasm")"
    mkdir -p "$dist/$game"
    cp "$manifest" "$dist/$game/manifest.json"
    cp "$wasm" "$dist/$game/$wasm_name"

    if (( size > max_bytes )); then
        echo "  ✗ $game: $size bytes (loader limit is $max_bytes)"
    else
        echo "  ✓ $game: $size bytes -> $dist/$game/$wasm_name"
    fi

    if command -v python3 >/dev/null 2>&1; then
        python3 check_wasm.py "$dist/$game/$wasm_name"
    fi
    found=$((found + 1))
done

if (( found == 0 )); then
    echo "error: no */manifest.json found" >&2
    exit 1
fi

echo
echo "Ready to copy: $PWD/$dist"
