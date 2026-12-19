#!/usr/bin/env bash
set -euo pipefail
echo "[G8Way] Installing rune-cli (if missing) and building compact Android APK..."
if ! command -v rune >/dev/null 2>&1; then
  cargo install --git https://github.com/anomalyco/rune --rev 04405c0 rune-cli
fi
rustup target add aarch64-linux-android armv7-linux-androideabi
rune android build --release --abi arm64-v8a,armeabi-v7a --compact
echo "[G8Way] APK build complete."
