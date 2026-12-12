#!/bin/sh
set -eu

# Universal Media Hub (UMH) NAS-Ready Entrypoint
# - When started as UID 10001 (default USER / Kubernetes runAsNonRoot), directly execs umh-host.
# - When started as root on Synology/TrueNAS/Unraid with PUID/PGID, remaps the `umh` account UID/GID,
#   aligns writable /data and /cache directories, grants /dev/dri GPU access if present, and drops
#   privileges via gosu before launching umh-host under tini.

PUID="${PUID:-${UMH_UID:-10001}}"
PGID="${PGID:-${UMH_GID:-10001}}"

if [ "$(id -u)" -eq 0 ]; then
    current_gid="$(id -g umh 2>/dev/null || echo 10001)"
    current_uid="$(id -u umh 2>/dev/null || echo 10001)"

    if [ "$PGID" != "$current_gid" ]; then
        groupmod -o -g "$PGID" umh
    fi
    if [ "$PUID" != "$current_uid" ]; then
        usermod -o -u "$PUID" umh
    fi

    mkdir -p /data /storage /cache/transcode
    chown "$PUID:$PGID" /data /cache /cache/transcode 2>/dev/null || true

    # Attach umh to host render/video groups when /dev/dri is passed through for VA-API / QSV.
    if [ -d /dev/dri ]; then
        for dev in /dev/dri/renderD* /dev/dri/card*; do
            [ -e "$dev" ] || continue
            dev_gid="$(stat -c '%g' "$dev" 2>/dev/null || true)"
            if [ -n "$dev_gid" ] && [ "$dev_gid" != "0" ]; then
                grp_name="umhdri_${dev_gid}"
                if ! getent group "$dev_gid" >/dev/null 2>&1; then
                    groupadd -g "$dev_gid" "$grp_name" 2>/dev/null || true
                fi
                existing_grp="$(getent group "$dev_gid" | cut -d: -f1)"
                if [ -n "$existing_grp" ]; then
                    usermod -aG "$existing_grp" umh 2>/dev/null || true
                fi
            fi
        done
    fi

    exec /usr/bin/tini -- /usr/sbin/gosu umh /usr/local/bin/umh-host "$@"
fi

exec /usr/bin/tini -- /usr/local/bin/umh-host "$@"
