#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

echo "[1/3] Checking Cargo.lock presence..."
if [ ! -f Cargo.lock ]; then
  echo "FAIL: Cargo.lock is missing. Pin dependencies before continuing."
  exit 1
fi

echo "[2/3] Checking for leaked personal local paths in tracked/project files..."
LEAKS=$(grep -rnE '(/home/[a-zA-Z0-9._-]+/|/Users/[a-zA-Z0-9._-]+/|[A-Za-z]:\\Users\\)' \
  src database resources docs Dockerfile docker-compose.yml Caddyfile .env.example .github README.md 2>/dev/null || true)

if [ -n "$LEAKS" ]; then
  echo "FAIL: Personal local paths detected:"
  echo "$LEAKS"
  exit 1
fi

echo "[3/3] Validating docker-compose.yml syntax..."
if command -v docker >/dev/null 2>&1; then
  APP_KEY="base64:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=" \
    docker compose config --quiet
else
  echo "WARN: docker CLI not found; skipped docker compose config check."
fi

echo "OK: Repository hygiene and Docker Compose validation passed."
