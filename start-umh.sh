#!/usr/bin/env bash
# Universal Media Hub — Zero-Command Launcher (Linux & macOS)
# Run with no flags: ./start-umh.sh
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$SCRIPT_DIR"

PORT="${UMH_PORT:-8080}"
BIND_ADDR="0.0.0.0:${PORT}"
NO_BROWSER="${UMH_NO_BROWSER:-0}"

echo "=== Universal Media Hub - Zero-Command Launcher ==="

find_host_bin() {
  for cand in \
    "${UMH_HOST_BIN:-}" \
    "${SCRIPT_DIR}/umh-host" \
    "${SCRIPT_DIR}/target/release/umh-host" \
    "${SCRIPT_DIR}/target/debug/umh-host" \
    "$(command -v umh-host 2>/dev/null || true)"; do
    if [[ -n "$cand" && -x "$cand" ]]; then
      echo "$cand"
      return 0
    fi
  done
  return 1
}

open_browser() {
  local url="$1"
  if [[ "$NO_BROWSER" == "1" ]]; then
    return 0
  fi
  if command -v open >/dev/null 2>&1; then
    open "$url" >/dev/null 2>&1 || true
  elif command -v xdg-open >/dev/null 2>&1; then
    xdg-open "$url" >/dev/null 2>&1 || true
  fi
}

setup_tailscale_if_ready() {
  if ! command -v tailscale >/dev/null 2>&1; then
    return 0
  fi
  if tailscale status --json 2>/dev/null | grep -q '"CertDomains": \['; then
    tailscale serve --bg "$PORT" >/dev/null 2>&1 && \
      echo "  -> Tailscale HTTPS serve enabled on port ${PORT}." || true
  fi
}

HOST_BIN="$(find_host_bin || true)"

if [[ -z "$HOST_BIN" ]] && command -v cargo >/dev/null 2>&1; then
  if [[ ! -f "${SCRIPT_DIR}/apps/web/build/index.html" ]] && command -v npm >/dev/null 2>&1; then
    echo "Building Web SPA bundle (first-time setup)..."
    (cd "${SCRIPT_DIR}/apps/web" && { [[ -d node_modules ]] || npm ci; } && npm run build)
  fi
  echo "Building umh-host release binary (first-time setup)..."
  cargo build --release --bin umh-host
  HOST_BIN="$(find_host_bin || true)"
fi

if [[ -z "$HOST_BIN" ]]; then
  COMPOSE_TOOL=""
  if command -v docker >/dev/null 2>&1; then
    COMPOSE_TOOL="docker"
  elif command -v podman >/dev/null 2>&1; then
    COMPOSE_TOOL="podman"
  fi
  if [[ -n "$COMPOSE_TOOL" ]]; then
    echo "Launching UMH via ${COMPOSE_TOOL} compose..."
    mkdir -p data/host storage
    if [[ ! -f .env && -f packaging/reverse-proxy/umh.env.example ]]; then
      cp packaging/reverse-proxy/umh.env.example .env
    fi
    "$COMPOSE_TOOL" compose up -d
    setup_tailscale_if_ready
    sleep 2
    open_browser "http://127.0.0.1:${PORT}"
    echo "UMH is starting at http://127.0.0.1:${PORT}"
    exit 0
  fi
  echo "Error: Could not find umh-host, cargo, docker, or podman." >&2
  exit 1
fi

setup_tailscale_if_ready
export UMH_BIND_ADDR="$BIND_ADDR"
echo "Starting: ${HOST_BIN} --bind ${BIND_ADDR} --role Hybrid"
echo "Open UI : http://127.0.0.1:${PORT}"
(sleep 2 && open_browser "http://127.0.0.1:${PORT}") &
exec "$HOST_BIN" --bind "$BIND_ADDR" --role Hybrid
