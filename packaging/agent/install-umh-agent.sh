#!/usr/bin/env bash
# Universal Media Hub — 1-Line Remote StorageAgent Onboarding Script (Linux & macOS)
# Usage:
#   curl -fsSL https://raw.githubusercontent.com/dayatin/UniversalMediaHub/master/packaging/agent/install-umh-agent.sh \
#     | bash -s -- --hub "https://hub.tailnet.ts.net" --code "ABCD-EFGH" --watch "$HOME/Media"

set -euo pipefail

HUB_URL=""
PAIR_CODE=""
WATCH_DIR="${HOME:-/tmp}/Media"
NODE_NAME="$(hostname 2>/dev/null || echo 'umh-agent')"
PORT="8091"
TAILSCALE_MTLS="0"
DATA_DIR="${UMH_AGENT_DATA_DIR:-${HOME:-/var/lib}/umh-agent}"

while [[ $# -gt 0 ]]; do
  case "$1" in
    --hub)
      HUB_URL="${2:-}"; shift 2 ;;
    --code|--pair-code)
      PAIR_CODE="${2:-}"; shift 2 ;;
    --watch)
      WATCH_DIR="${2:-}"; shift 2 ;;
    --name)
      NODE_NAME="${2:-}"; shift 2 ;;
    --port)
      PORT="${2:-}"; shift 2 ;;
    --tailscale-mtls)
      TAILSCALE_MTLS="1"; shift ;;
    -h|--help)
      echo "Usage: install-umh-agent.sh --hub <URL> --code <XXXX-XXXX> [--watch <DIR>] [--name <NAME>] [--port <PORT>] [--tailscale-mtls]"
      exit 0 ;;
    *)
      echo "Unknown option: $1" >&2; exit 1 ;;
  esac
done

if [[ -z "$HUB_URL" || -z "$PAIR_CODE" ]]; then
  echo "Error: --hub and --code <XXXX-XXXX> are required." >&2
  exit 1
fi

NORM_CODE="$(echo "$PAIR_CODE" | tr '[:lower:]' '[:upper:]' | tr -cd 'A-Z0-9-')"
if [[ ! "$NORM_CODE" =~ ^[A-Z0-9]{4}-[A-Z0-9]{4}$ ]]; then
  echo "Error: Invalid pairing code '$PAIR_CODE' (expected XXXX-XXXX)." >&2
  exit 1
fi

mkdir -p "$DATA_DIR" "$WATCH_DIR"

HOST_BIN=""
if [[ -n "${UMH_HOST_BIN:-}" && -x "${UMH_HOST_BIN}" ]]; then
  HOST_BIN="${UMH_HOST_BIN}"
elif command -v umh-host >/dev/null 2>&1; then
  HOST_BIN="$(command -v umh-host)"
elif [[ -x "./target/release/umh-host" ]]; then
  HOST_BIN="./target/release/umh-host"
elif [[ -x "./target/debug/umh-host" ]]; then
  HOST_BIN="./target/debug/umh-host"
fi

if [[ -z "$HOST_BIN" ]]; then
  if command -v docker >/dev/null 2>&1; then
    echo "umh-host binary not found on PATH; launching UMH StorageAgent via Docker container..."
    EXTRA_ARGS=()
    if [[ "$TAILSCALE_MTLS" == "1" ]]; then
      EXTRA_ARGS+=(--env "UMH_AGENT_TAILSCALE_MTLS=true")
    fi
    exec docker run -d \
      --name "umh-agent-${NODE_NAME}" \
      --restart unless-stopped \
      -p "${PORT}:${PORT}" \
      -v "${WATCH_DIR}:/media:ro" \
      -v "${DATA_DIR}:/var/lib/umh" \
      -e "UMH_ROLE=StorageAgent" \
      -e "UMH_HUB_URL=${HUB_URL}" \
      -e "UMH_AGENT_PAIR_CODE=${NORM_CODE}" \
      -e "UMH_AGENT_WATCH_DIRS=/media" \
      -e "UMH_NODE_NAME=${NODE_NAME}" \
      -e "UMH_BIND_ADDR=0.0.0.0:${PORT}" \
      "${EXTRA_ARGS[@]}" \
      ghcr.io/dayatin/umh-host:latest
  fi
  echo "Error: Neither 'umh-host' binary nor 'docker' found. Install UMH or Docker first." >&2
  exit 1
fi

echo "Starting Universal Media Hub StorageAgent '$NODE_NAME' pairing to $HUB_URL ..."
ARGS=(
  --bind "0.0.0.0:${PORT}"
  --role StorageAgent
  --hub "$HUB_URL"
  --pair-code "$NORM_CODE"
  --watch "$WATCH_DIR"
  --name "$NODE_NAME"
)
if [[ "$TAILSCALE_MTLS" == "1" ]]; then
  ARGS+=(--tailscale-mtls)
fi

export UMH_DATA_DIR="$DATA_DIR"
exec "$HOST_BIN" "${ARGS[@]}"
