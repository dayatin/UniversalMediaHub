#!/usr/bin/env bash
# Universal Media Hub — Zero-Flag Interactive Remote Storage Wizard (Linux & macOS)
# Just run: ./add-remote-storage.sh
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

pick_folder() {
  local title="$1"
  local picked=""
  if [[ "$(uname -s)" == "Darwin" ]] && command -v osascript >/dev/null 2>&1; then
    picked="$(osascript -e "POSIX path of (choose folder with prompt \"${title}\")" 2>/dev/null || true)"
  elif command -v zenity >/dev/null 2>&1 && [[ -n "${DISPLAY:-}${WAYLAND_DISPLAY:-}" ]]; then
    picked="$(zenity --file-selection --directory --title="$title" 2>/dev/null || true)"
  elif command -v kdialog >/dev/null 2>&1 && [[ -n "${DISPLAY:-}${WAYLAND_DISPLAY:-}" ]]; then
    picked="$(kdialog --getexistingdirectory "$HOME" --title "$title" 2>/dev/null || true)"
  fi
  if [[ -n "$picked" ]]; then
    echo "${picked%/}"
    return 0
  fi
  read -r -p "${title} (default: ${HOME}/Media): " picked
  echo "${picked:-${HOME}/Media}"
}

find_bin() {
  local name="$1"
  for cand in \
    "${SCRIPT_DIR}/${name}" \
    "${SCRIPT_DIR}/target/release/${name}" \
    "${SCRIPT_DIR}/target/debug/${name}" \
    "$(command -v "$name" 2>/dev/null || true)"; do
    if [[ -n "$cand" && -x "$cand" ]]; then
      echo "$cand"
      return 0
    fi
  done
  return 1
}

echo "=== Universal Media Hub - 1-Click Remote Storage Wizard ==="
echo ""
echo "  [1] Join an existing Primary Hub (StorageAgent using XXXX-XXXX code)"
echo "  [2] Run standalone device node on this machine (umh-node, zero central server)"
echo ""
read -r -p "Select mode [1 or 2] (default 1): " MODE
MODE="${MODE:-1}"

DEFAULT_NAME="$(hostname 2>/dev/null || echo 'umh-device')"
read -r -p "Friendly name for this device (default: ${DEFAULT_NAME}): " NODE_NAME
NODE_NAME="${NODE_NAME:-$DEFAULT_NAME}"

WATCH_DIR="$(pick_folder "Select folder or drive to share with UMH")"
mkdir -p "$WATCH_DIR"
echo "  -> Selected folder: ${WATCH_DIR}"

if [[ "$MODE" == "2" ]]; then
  NODE_BIN="$(find_bin umh-node || true)"
  if [[ -z "$NODE_BIN" ]] && command -v cargo >/dev/null 2>&1; then
    echo "Building umh-node release binary (first-time setup)..."
    (cd "$SCRIPT_DIR" && cargo build --release --bin umh-node)
    NODE_BIN="$(find_bin umh-node || true)"
  fi
  if [[ -z "$NODE_BIN" ]]; then
    echo "Error: Could not find umh-node binary or cargo." >&2
    exit 1
  fi
  DATA_DIR="${UMH_NODE_DATA_DIR:-${HOME}/umh-node-data}"
  mkdir -p "$DATA_DIR"
  echo "Starting standalone umh-node '${NODE_NAME}' sharing '${WATCH_DIR}' on 0.0.0.0:8090..."
  exec "$NODE_BIN" --data-dir "$DATA_DIR" --name "$NODE_NAME" --root "$WATCH_DIR" --bind "0.0.0.0:8090"
fi

read -r -p "Primary Hub URL (e.g. https://my-pc.tailnet.ts.net): " HUB_URL
read -r -p "5-minute pairing code from Storage Studio (XXXX-XXXX): " PAIR_CODE

EXTRA_ARGS=()
if command -v tailscale >/dev/null 2>&1; then
  read -r -p "Both devices on Tailscale? Enable Tailscale mTLS [y/N]: " TS_ANS
  if [[ "$TS_ANS" =~ ^[yY] ]]; then
    EXTRA_ARGS+=(--tailscale-mtls)
  fi
fi

HOST_BIN="$(find_bin umh-host || true)"
if [[ -n "$HOST_BIN" ]]; then
  export UMH_HOST_BIN="$HOST_BIN"
fi

exec "${SCRIPT_DIR}/packaging/agent/install-umh-agent.sh" \
  --hub "$HUB_URL" \
  --code "$PAIR_CODE" \
  --watch "$WATCH_DIR" \
  --name "$NODE_NAME" \
  "${EXTRA_ARGS[@]}"
