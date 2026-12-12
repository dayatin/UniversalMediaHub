---
trigger: model_decision
description: >-
  Apply when modifying CORS middleware, Private Network Access (PNA) headers,
  authentication, device pairing, RBAC/ACLs, Cloudflare Pages/Workers/R2 configs,
  or Cargo supply-chain dependencies (Cargo.toml, deny.toml, CI security workflows).
---

# Security & Cloudflare Edge Architecture Rules

1. **Strict Origin Allowlisting (No Wildcard PNA):** NEVER combine wildcard origin matching (`*`, `https://*.pages.dev`, `https://*.workers.dev`) with `Access-Control-Allow-Private-Network: true`. Only explicitly configured exact origins (normalized scheme + host + optional port) may receive CORS + PNA preflight headers.
2. **Noise / X25519 / Ed25519 Cryptographic Boundaries:** Enforce mutual Ed25519 verification on federation & device pairing, `X25519 + ChaCha20-Poly1305` E2EE across `umh-relay` tunnels, and `UMH-DEV-...` fingerprint confirmation before trusting `?hub=` or manual remote URL switches.
3. **Cloudflare Free-Tier Quotas & Policy Boundaries:**
   - **Pages:** `<= 25 MiB` per static asset; unlimited bandwidth for SPA assets only.
   - **Workers + KV / D1:** Zero-knowledge discovery/signaling only; stay well within Free-Tier `100,000` requests/day and D1/KV read/write quotas.
   - **R2 (`10 GB` Free Tier, `$0` egress):** Use strictly for bounded metadata, thumbnails, and encrypted `UMHENCB1` backups—never mirror raw multi-terabyte media libraries or proxy bulk video through Cloudflare Tunnel.
4. **Supply Chain & Secret Hygiene:** Run `cargo deny check` and `cargo audit` on every security/dependency subphase; block hardcoded tokens, private keys, or test credentials in tracked files.
