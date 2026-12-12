#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

echo "[1/7] Checking Rust formatting (cargo fmt --check)..."
cargo fmt --check

echo "[2/7] Running Clippy (cargo clippy --locked --all-targets -- -D warnings)..."
cargo clippy --locked --all-targets -- -D warnings

echo "[3/7] Running Rust tests (cargo test --locked)..."
cargo test --locked

echo "[4/7] Typechecking frontend (npm run types:check)..."
npm run types:check

echo "[5/7] Checking frontend lint/format (npm run check)..."
npm run check

echo "[6/7] Building frontend assets (npm run build)..."
npm run build

echo "[7/7] Checking repository hygiene (./scripts/check-repo-hygiene.sh)..."
./scripts/check-repo-hygiene.sh

echo "OK: All 7 verification checks passed."
