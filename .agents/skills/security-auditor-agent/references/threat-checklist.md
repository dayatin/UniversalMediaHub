# UMH Security & Threat Verification Checklist

## 1. Split-Origin CORS & Private Network Access (PNA)
- [ ] `Access-Control-Allow-Private-Network: true` is emitted ONLY when `Origin` exactly matches an explicitly configured allowlist entry.
- [ ] Wildcard `*`, `https://*.pages.dev`, and `https://*.workers.dev` are disallowed for unverified PNA preflights targeting Tailscale (`100.64.0.0/10`) or LAN (`127.0.0.1`, `192.168.*`, `10.*`).
- [ ] `Range`, `Content-Range`, `Accept-Ranges`, `Authorization`, and `Content-Type` headers are scoped cleanly without `Allow-Origin: *` + `Allow-Credentials: true`.

## 2. Host Identity & `?hub=` Spoofing Defense
- [ ] Any `?hub=` query override, `/umh-config.json` update, or manual endpoint change fetches host identity (`UMH-DEV-...`) and prompts/pins fingerprint before transmitting credentials or Bearer tokens.
- [ ] Quick-Connect (`umh://connect`) codes stay single-use, 5-minute TTL, rate-limited (3-strike / sliding `429 Retry-After`).

## 3. Filesystem, RBAC & Cryptographic Invariants
- [ ] `StorageSandbox` blocks root drives, system directories, `..` / `%2e%2e`, null bytes, Windows ADS (`:`), DOS device names, and symlink/junction escapes.
- [ ] `None` ACL hides items from catalog, search (FTS5), photos, and file listings; `ReadOnly` returns `403` on mutations/edits/deletes.
- [ ] BLAKE3 audit chain, Argon2id hashes, Ed25519 signatures, and ChaCha20-Poly1305 encrypted tunnels/backups have zero hardcoded secrets or test keys in tracked production paths.

## 4. Supply Chain Hygiene
- [ ] `cargo deny check` passes (`licenses`, `bans`, `sources`, `advisories`).
- [ ] `cargo audit` passes with 0 unmitigated RustSec advisories.
