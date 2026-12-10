#!/usr/bin/env bash
# Clean-machine install verification: builds release artifacts in an isolated
# target dir and checks both binaries start. Run from the repository root.
set -euo pipefail

cd "$(dirname "$0")/.."

TARGET_DIR="${TMPDIR:-/tmp}/faraday-install-check-$$"
echo "[1/4] Building release artifacts in isolated target dir: $TARGET_DIR"
CARGO_TARGET_DIR="$TARGET_DIR" cargo build --release --bins

echo "[2/4] Checking binaries exist"
for bin in faraday faraday-emu; do
    test -x "$TARGET_DIR/release/$bin" || { echo "missing: $bin"; exit 1; }
done

echo "[3/4] Running binaries"
"$TARGET_DIR/release/faraday" --version
"$TARGET_DIR/release/faraday-emu" --version

echo "[4/4] Cleaning up"
rm -rf "$TARGET_DIR"

echo "Install verification passed."
