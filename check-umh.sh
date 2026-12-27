#!/usr/bin/env bash
# Universal Media Hub (UMH) — Full System Health, Streaming, Access & Transfer Doctor (Linux/macOS)
# Usage: ./check-umh.sh [PORT] [HUB_URL]
set -uo pipefail

PORT="${1:-${UMH_PORT:-8080}}"
HUB_URL="${2:-http://127.0.0.1:${PORT}}"
HUB_URL="${HUB_URL%/}"

PASS=0 WARN=0 FAIL=0 INFO=0
ACTIONS=()

check() {
  local status="$1" name="$2" detail="$3" fix="${4:-}"
  printf "  [%-4s] %-34s %s\n" "$status" "$name" "$detail"
  case "$status" in
    PASS) ((PASS++)) ;;
    WARN) ((WARN++)); [[ -n "$fix" ]] && ACTIONS+=("[WARN] $name -> $fix") ;;
    FAIL) ((FAIL++)); [[ -n "$fix" ]] && ACTIONS+=("[FAIL] $name -> $fix") ;;
    *)    ((INFO++)) ;;
  esac
}

echo "=================================================================="
echo "  Universal Media Hub (UMH) - Full Readiness & Streaming Doctor"
echo "=================================================================="

echo ""
echo "=== 1. Binaries & Media Tools ==="
if pgrep -x umh-host >/dev/null 2>&1; then
  check PASS "umh-host process" "Running"
else
  check FAIL "umh-host process" "Not running" "Run ./start-umh.sh to start the Hub."
fi

if command -v ffmpeg >/dev/null 2>&1; then
  check PASS "FFmpeg (transcode/remux)" "$(ffmpeg -version 2>/dev/null | head -n 1)"
else
  check WARN "FFmpeg (transcode/remux)" "Not found on PATH" "Install ffmpeg for transcoding & thumbnails."
fi

if command -v ffprobe >/dev/null 2>&1; then
  check PASS "FFprobe (media analysis)" "$(command -v ffprobe)"
else
  check WARN "FFprobe (media analysis)" "Not found on PATH" "Install ffmpeg (includes ffprobe)."
fi

echo ""
echo "=== 2. Hub API, Database & Web UI ==="
if curl -fsS --max-time 4 "${HUB_URL}/health/liveness" >/dev/null 2>&1; then
  check PASS "Liveness probe" "HTTP 200 at ${HUB_URL}/health/liveness"
else
  check FAIL "Liveness probe" "Unreachable at ${HUB_URL}/health/liveness" "Start UMH via ./start-umh.sh."
fi

READY_JSON="$(curl -fsS --max-time 4 "${HUB_URL}/health/readiness" 2>/dev/null || true)"
if [[ -n "$READY_JSON" ]] && echo "$READY_JSON" | grep -q '"ready":true'; then
  check PASS "Readiness & DB probe" "ready=true"
else
  check FAIL "Readiness & DB probe" "Not ready (${READY_JSON:-no response})" "Check logs and run umh-host --migrate-check."
fi

if curl -fsS --max-time 4 "${HUB_URL}/api/v1/system/ping" >/dev/null 2>&1; then
  check PASS "System ping" "HTTP 200"
else
  check FAIL "System ping" "Unreachable" "Check port ${PORT}."
fi

if curl -fsS --max-time 4 "${HUB_URL}/" | grep -qi "<html"; then
  check PASS "Embedded Web SPA" "Serving HTML at ${HUB_URL}/"
else
  check WARN "Embedded Web SPA" "Did not receive HTML SPA" "Run 'npm run build' in apps/web and rebuild umh-host."
fi

for tok in "data/setup_token.txt" "data/host/setup_token.txt" "${UMH_DATA_DIR:-/nonexistent}/setup_token.txt"; do
  if [[ -f "$tok" ]]; then
    check WARN "Admin account bootstrap" "Pending token found at $tok" "Open ${HUB_URL}/ and complete first-run setup."
    break
  fi
done

echo ""
echo "=== 3. Remote Access (Tailscale / Cloudflare) ==="
if command -v tailscale >/dev/null 2>&1; then
  TS_JSON="$(tailscale status --json 2>/dev/null || true)"
  if echo "$TS_JSON" | grep -q '"BackendState": "Running"'; then
    if echo "$TS_JSON" | grep -q '"CertDomains": \['; then
      check PASS "Tailscale HTTPS" "Connected with HTTPS Certificates enabled"
    else
      check WARN "Tailscale HTTPS Certs" "Connected, HTTPS Certs not enabled" "Enable MagicDNS & HTTPS Certificates at https://login.tailscale.com/admin/dns."
    fi
  else
    check WARN "Tailscale status" "Installed but not connected" "Run 'tailscale up' to sign in."
  fi
else
  check WARN "Tailscale" "Not installed" "Install Tailscale for zero-port remote HTTPS."
fi

if [[ -n "${UMH_API_TOKEN:-}" ]]; then
  ROOTS_JSON="$(curl -fsS --max-time 4 -H "Authorization: Bearer ${UMH_API_TOKEN}" "${HUB_URL}/api/v1/storage/roots" 2>/dev/null || true)"
  if [[ -n "$ROOTS_JSON" ]]; then
    check PASS "Authenticated storage check" "Storage roots API reachable"
  else
    check WARN "Authenticated storage check" "Token rejected or unreachable" "Refresh UMH_API_TOKEN."
  fi
else
  check INFO "Deep root/stream check" "Skipped (export UMH_API_TOKEN to probe roots & streaming)"
fi

echo ""
echo "=================================================================="
echo "  SUMMARY: ${PASS} PASS  |  ${WARN} WARN  |  ${FAIL} FAIL  |  ${INFO} INFO"
if [[ "$FAIL" -gt 0 ]]; then
  echo "  VERDICT: NOT READY — Fix FAIL item(s) below."
elif [[ "$WARN" -gt 0 ]]; then
  echo "  VERDICT: READY WITH WARNINGS — Local works; review WARN items."
else
  echo "  VERDICT: ALL CHECKS PERFECT!"
fi
echo "=================================================================="

if [[ "${#ACTIONS[@]}" -gt 0 ]]; then
  echo ""
  echo "What's Missing / Recommended Actions:"
  for a in "${ACTIONS[@]}"; do
    echo "  - $a"
  done
fi
[[ "$FAIL" -eq 0 ]]
