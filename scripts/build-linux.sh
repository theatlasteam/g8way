#!/usr/bin/env bash
set -euo pipefail
echo "[G8Way] Building native Linux release binary..."
cargo build --release --bin g8way
echo "[G8Way] Done: target/release/g8way"
