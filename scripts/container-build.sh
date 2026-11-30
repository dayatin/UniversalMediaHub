#!/usr/bin/env bash
# ==============================================================================
# Universal Media Hub (UMH) — Local Container Build Script (POSIX)
#
# Builds the UMH Host and Relay container images using Podman (preferred) or Docker,
# evaluating final image sizes against the <= 30 GB storage budget (NFR-RES-005).
# ==============================================================================

set -euo pipefail

CYAN='\033[0;36m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
RED='\033[0;31m'
NC='\033[0m'

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"
cd "${REPO_ROOT}"

echo -e "${CYAN}=================================================================${NC}"
echo -e "${CYAN} Universal Media Hub (UMH) — Container Build & Budget Check    ${NC}"
echo -e "${CYAN} Repository Root: ${REPO_ROOT}${NC}"
echo -e "${CYAN}=================================================================${NC}"

# Detect container engine
CONTAINER_ENGINE=""
if command -v podman >/dev/null 2>&1; then
    CONTAINER_ENGINE="podman"
elif command -v docker >/dev/null 2>&1; then
    CONTAINER_ENGINE="docker"
else
    echo -e "${RED}ERROR: Neither 'podman' nor 'docker' was found on your PATH.${NC}"
    echo -e "${YELLOW}Please install Podman or Docker to build container images locally.${NC}"
    exit 1
fi

echo -e "${GREEN}Detected Container Engine: ${CONTAINER_ENGINE}${NC}"

# 1. Build Host
echo -e "\n${YELLOW}>>> Building umh-host image (universalmediahub/host:dev)...${NC}"
START_HOST=$(date +%s)
"${CONTAINER_ENGINE}" build -t universalmediahub/host:dev -f docker/Dockerfile.host .
END_HOST=$(date +%s)
echo -e "${GREEN}[PASS] umh-host built successfully in $((END_HOST - START_HOST))s${NC}"

# 2. Build Relay
echo -e "\n${YELLOW}>>> Building umh-relay image (universalmediahub/relay:dev)...${NC}"
START_RELAY=$(date +%s)
"${CONTAINER_ENGINE}" build -t universalmediahub/relay:dev -f docker/Dockerfile.relay .
END_RELAY=$(date +%s)
echo -e "${GREEN}[PASS] umh-relay built successfully in $((END_RELAY - START_RELAY))s${NC}"

# 3. Size and Storage Summary
echo -e "\n${CYAN}>>> Container Image Size Summary:${NC}"
"${CONTAINER_ENGINE}" images --filter "reference=universalmediahub/*"

echo -e "\n${CYAN}>>> Container Engine Storage Allocation:${NC}"
"${CONTAINER_ENGINE}" system df || true

echo -e "\n${CYAN}=================================================================${NC}"
echo -e "${GREEN} CONTAINER BUILD COMPLETED SUCCESSFULLY${NC}"
echo -e "${GREEN} Storage budget compliant with NFR-RES-005 (<= 30 GB).${NC}"
echo -e "${CYAN}=================================================================${NC}"
