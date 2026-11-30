#!/usr/bin/env bash
# ==============================================================================
# Universal Media Hub (UMH) — Production Backup Maintenance & Retention Script
# Governed by: ADR-003, NFR-REL-002, UMH-ADMIN-DIAG-BASELINE-V1.0
# ==============================================================================
set -euo pipefail

BACKUP_DIR="${UMH_BACKUP_DIR:-/var/lib/umh/backups}"
API_URL="${UMH_API_URL:-http://127.0.0.1:8080}"
ADMIN_TOKEN="${UMH_ADMIN_TOKEN:-}"
KEEP_DAILIES="${KEEP_DAILIES:-7}"
DRY_RUN="${DRY_RUN:-false}"

log_json() {
    local level="$1"
    local message="$2"
    local details="${3:-{}}"
    local ts
    ts="$(date -u +"%Y-%m-%dT%H:%M:%SZ")"
    printf '{"timestamp":"%s","level":"%s","message":"%s","context":%s}\n' "$ts" "$level" "$message" "$details"
}

log_json "INFO" "Starting UMH backup maintenance run" "{\"backup_dir\":\"$BACKUP_DIR\",\"keep_dailies\":$KEEP_DAILIES,\"dry_run\":$DRY_RUN}"

# 1. Ensure backup directory exists
if [ ! -d "$BACKUP_DIR" ]; then
    if [ "$DRY_RUN" = "false" ]; then
        mkdir -p "$BACKUP_DIR"
    fi
    log_json "INFO" "Created backup destination directory" "{\"path\":\"$BACKUP_DIR\"}"
fi

# 2. Trigger API backup snapshot if API is reachable
if [ "$DRY_RUN" = "false" ]; then
    AUTH_HEADER=""
    if [ -n "$ADMIN_TOKEN" ]; then
        AUTH_HEADER="Authorization: Bearer $ADMIN_TOKEN"
    fi

    CREATE_URL="$API_URL/api/v1/admin/backup/create"
    log_json "INFO" "Requesting backup bundle creation via API" "{\"endpoint\":\"$CREATE_URL\"}"

    if command -v curl >/dev/null 2>&1; then
        HTTP_RESPONSE=$(curl -s -w "\n%{http_code}" -X POST \
            ${AUTH_HEADER:+-H "$AUTH_HEADER"} \
            --connect-timeout 5 \
            --max-time 180 \
            "$CREATE_URL" 2>/dev/null || true)
        
        HTTP_CODE=$(echo "$HTTP_RESPONSE" | tail -n1)
        RESPONSE_BODY=$(echo "$HTTP_RESPONSE" | sed '$d')

        if [ "$HTTP_CODE" = "200" ] || [ "$HTTP_CODE" = "201" ]; then
            log_json "INFO" "Backup creation request completed successfully" "{\"http_code\":$HTTP_CODE}"
        else
            log_json "WARN" "API backup trigger returned non-success; checking local filesystem" "{\"http_code\":\"$HTTP_CODE\"}"
        fi
    fi
fi

# 3. Verify integrity of existing .umh-bundle files
BUNDLES=($(find "$BACKUP_DIR" -maxdepth 1 -name "*.umh-bundle" -type f | sort -r))
TOTAL_BUNDLES=${#BUNDLES[@]}
log_json "INFO" "Discovered backup bundles for retention check" "{\"count\":$TOTAL_BUNDLES}"

for bundle in "${BUNDLES[@]}"; do
    if [ -f "$bundle" ]; then
        MAGIC=$(head -c 8 "$bundle" || true)
        if [ "$MAGIC" != "UMHBACK1" ]; then
            log_json "ERROR" "Bundle header magic mismatch" "{\"file\":\"$(basename "$bundle")\",\"expected\":\"UMHBACK1\"}"
        else
            SIZE=$(stat -c%s "$bundle" 2>/dev/null || stat -f%z "$bundle" 2>/dev/null || echo 0)
            log_json "DEBUG" "Bundle header validated" "{\"file\":\"$(basename "$bundle")\",\"size_bytes\":$SIZE}"
        fi
    fi
done

# 4. Retention Policy Enforcement (Prune old daily backups beyond KEEP_DAILIES)
if [ "$TOTAL_BUNDLES" -gt "$KEEP_DAILIES" ]; then
    EXCESS=$((TOTAL_BUNDLES - KEEP_DAILIES))
    PRUNE_TARGETS=("${BUNDLES[@]:$KEEP_DAILIES}")
    
    for item in "${PRUNE_TARGETS[@]}"; do
        log_json "INFO" "Pruning expired backup bundle" "{\"file\":\"$(basename "$item")\",\"dry_run\":$DRY_RUN}"
        if [ "$DRY_RUN" = "false" ]; then
            rm -f "$item"
        fi
    done
fi

log_json "INFO" "UMH backup maintenance execution completed successfully" "{}"
