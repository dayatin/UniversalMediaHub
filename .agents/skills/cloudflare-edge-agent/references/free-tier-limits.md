# Cloudflare Free-Tier Quotas & UMH Architecture Boundaries

| Service | Free-Tier Ceiling | Permitted UMH Workload | Prohibited Workload |
| :--- | :--- | :--- | :--- |
| **Cloudflare Pages** | 25 MiB max single asset; 500 builds/month | Static SvelteKit SPA (`apps/web/build`) + `/umh-config.json` | Storing media files or server binaries inside SPA assets |
| **Cloudflare Workers** | 100,000 req/day; 10 ms CPU/invocation; 3 MiB script (after compression) | Zero-knowledge Hub registry lookup, `?hub=` token exchange, WebRTC/Tailscale signaling | Heavy video transcoding, FFmpeg execution, or long-lived media proxy streams |
| **Cloudflare KV** | 100,000 reads/day; 1,000 writes/day; 1 GB storage | Ephemeral encrypted Hub endpoint records & pairing signaling tokens | Frequent high-churn analytics counters or bulk file metadata |
| **Cloudflare D1** | 5 GB storage; 5M rows read/day; 100k rows written/day | Compact multi-hub directory & signed fingerprint metadata | Mirroring full 100k-item file catalogs or FTS blobs |
| **Cloudflare R2** | 10 GB storage/month; 1M Class A ops; 10M Class B ops; `$0` egress | Compressed WebP thumbnails, trickplay sprites, `.nfo` caches, encrypted `UMHENCB1` DB backups (hard cap `< 9.5 GB`) | Bulk raw MKV/MP4 movie storage beyond 10 GB free cap |
| **Cloudflare Tunnel** | Free in Zero Trust | Optional light control/API/SPA access when Tailscale is unavailable | Bulk uncached public video CDN streaming (ToS risk) |
