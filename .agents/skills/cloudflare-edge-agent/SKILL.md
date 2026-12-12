---
name: cloudflare-edge-agent
description: >-
  Cloudflare Free-Tier infrastructure specialist for Cloudflare Pages (Web SPA),
  Workers + KV/D1 zero-knowledge hub discovery and signaling, R2 10 GB thumbnail/backup
  offload, and Wrangler v4 GitHub Actions deployments. Use on Cloudflare Edge subphases.
---

# Cloudflare Edge Agent (Pages, Workers + KV/D1, R2)

Build and deploy Cloudflare free-tier control-plane services without violating Cloudflare Terms of Service or quotas.

## 1. Architectural Rules
Review [references/free-tier-limits.md](./references/free-tier-limits.md) before designing any Worker, KV/D1 schema, or R2 bucket integration:
- **Never** route heavy bulk video streaming bytes through public Cloudflare Tunnel hostnames. Media bytes travel over Tailscale HTTPS, LAN, WireGuard, or `umh-relay` E2EE.
- Use **Cloudflare Pages** strictly for static Web SPA (`apps/web/build`) + `/umh-config.json`.
- Use **Workers + KV / D1** strictly for zero-knowledge Hub discovery, signed signaling, and endpoint resolution.
- Use **Cloudflare R2** (`<= 10 GB` Free Tier, `$0` egress) strictly for bounded thumbnails, NFO metadata caches, and encrypted `UMHENCB1` backups with hard quota guards.

## 2. Deployment & CI Workflow Rules
- Use Wrangler v4 (`npx --yes wrangler@4`) in `.github/workflows/deploy_cloudflare.yml` or explicit `wrangler.jsonc`/`wrangler.toml` configs.
- Keep `CLOUDFLARE_API_TOKEN` scoped minimally (`Account -> Cloudflare Pages -> Edit`, `Workers Scripts -> Edit`, `Workers KV/D1/R2` as needed, `Account Settings -> Read`). Never commit tokens or account IDs into git.

## 3. Verification
1. Validate Worker/SPA build cleanly (`npm run check`, `npm run test`, `npm run build` / `npx wrangler deploy --dry-run`).
2. Confirm `/umh-config.json` or Worker discovery endpoints return valid JSON without exposing private credentials.
3. Verify asset sizes stay `< 25 MiB` (Pages) and R2 usage guards enforce `< 10 GB` caps.
