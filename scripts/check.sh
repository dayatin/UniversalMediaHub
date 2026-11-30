#!/usr/bin/env bash
# ==============================================================================
# Universal Media Hub (UMH) — Local Verification & Pre-Commit Check Script (POSIX)
#
# Runs the complete set of automated gates required by CI:
#   1. Code Formatting (cargo fmt --all -- --check)
#   2. Linter & Static Analysis (cargo clippy --workspace --all-targets -- -D warnings)
#   3. Unit & Integration Tests (cargo test --workspace --all-targets)
#   4. License, Bans & Supply Chain Audit (cargo deny check licenses bans sources)
# ==============================================================================

set -euo pipefail

# ANSI color codes
CYAN='\033[0;36m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
RED='\033[0;31m'
NC='\033[0m' # No Color

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"
cd "${REPO_ROOT}"

echo -e "${CYAN}=================================================================${NC}"
echo -e "${CYAN} Universal Media Hub (UMH) — Local CI / Pre-Commit Verification ${NC}"
echo -e "${CYAN} Repository Root: ${REPO_ROOT}${NC}"
echo -e "${CYAN}=================================================================${NC}"

START_TIME=$(date +%s)
FAILED_STEPS=()

run_step() {
    local step_name="$1"
    shift
    echo -e "\n${YELLOW}>>> Running: ${step_name}...${NC}"
    local step_start=$(date +%s)

    if "$@"; then
        local step_end=$(date +%s)
        local elapsed=$((step_end - step_start))
        echo -e "${GREEN}[PASS] ${step_name} (Elapsed: ${elapsed}s)${NC}"
    else
        local step_end=$(date +%s)
        local elapsed=$((step_end - step_start))
        echo -e "${RED}[FAIL] ${step_name} (Elapsed: ${elapsed}s)${NC}"
        FAILED_STEPS+=("${step_name}")
    fi
}

# 1. Formatting
run_step "Code Formatting (cargo fmt)" cargo fmt --all -- --check

# 2. Clippy
run_step "Static Analysis (cargo clippy)" cargo clippy --workspace --all-targets -- -D warnings

# 3. Tests
run_step "Workspace Tests (cargo test)" cargo test --workspace --all-targets

# 4. Cargo Deny
if [ "${1:-}" != "--skip-deny" ]; then
    if command -v cargo-deny >/dev/null 2>&1; then
        run_step "License & Supply Chain Audit (cargo deny)" cargo deny check licenses bans sources
    else
        echo -e "\n${YELLOW}WARNING: cargo-deny is not installed. To install: cargo install --locked cargo-deny${NC}"
        FAILED_STEPS+=("License & Supply Chain Audit (cargo-deny binary not installed)")
    fi
else
    echo -e "\n[SKIPPED] License & Supply Chain Audit (cargo deny) [--skip-deny flag specified]"
fi

TOTAL_END=$(date +%s)
TOTAL_ELAPSED=$((TOTAL_END - START_TIME))

echo -e "\n${CYAN}=================================================================${NC}"
if [ ${#FAILED_STEPS[@]} -eq 0 ]; then
    echo -e "${GREEN} ALL CHECKS PASSED in ${TOTAL_ELAPSED}s${NC}"
    echo -e "${GREEN} Workspace is clean and ready for commit / push.${NC}"
    echo -e "${CYAN}=================================================================${NC}"
    exit 0
else
    echo -e "${RED} FAILED: The following ${#FAILED_STEPS[@]} check(s) did not pass:${NC}"
    for step in "${FAILED_STEPS[@]}"; do
        echo -e "${RED}  - ${step}${NC}"
    done
    echo -e "${RED} Total elapsed time: ${TOTAL_ELAPSED}s${NC}"
    echo -e "${CYAN}=================================================================${NC}"
    exit 1
fi
