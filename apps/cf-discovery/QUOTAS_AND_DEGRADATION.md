# Cloudflare Coordination Quotas, Pricing Boundaries & Graceful Degradation

**Component:** `apps/cf-discovery` (`FR-CLOUD-001`, `FR-CLOUD-002`, `FR-CLOUD-003`)  
**Principle:** UMH **never** promises unlimited free cloud service and **never** silently uploads original user media to cloud storage.

---

## 1. Cloudflare Service Roles & Published Quotas

| Cloudflare Primitive | Role in UMH | Free-Tier Limits (Subject to Cloudflare Changes) | Paid Plan / Cost Considerations |
| :--- | :--- | :--- | :--- |
| **Cloudflare Pages** | Static `apps/web` PWA SPA hosting | Unlimited static requests; max `25 MiB` per asset | Free for static SPA; never serves media files |
| **Cloudflare Workers** | Zero-knowledge Ed25519 control plane (discovery, pairing, D1/DO routing) | `100,000` requests/day, `10 ms` CPU time/invocation | Workers Paid (\$5/mo) adds `10M` req/mo included. **NOT a generic UDP/TCP TURN or media relay.** |
| **Cloudflare KV** | Short-TTL hub codes & endpoint manifests | `100,000` reads/day, `1,000` writes/day, `1 GB` storage | Keep hub heartbeats infrequent (e.g. every 30–60m or on IP change) to stay well under `1,000` writes/day |
| **Cloudflare D1** | Optional device public-key registry, revocations & metadata event cursors | `5,000,000` rows read/day, `100,000` rows written/day, `5 GB` storage | Never store file contents or per-chunk logs in D1 |
| **Durable Objects (Opt-In)** | Real-time WebRTC SDP/ICE signaling rooms & ephemeral peer presence | Limited free-tier SQLite DO allowance; WebSocket/duration billing applies on Paid plans | Strictly opt-in (`SIGNALING_ROOM` binding). Omit binding for pure KV+D1 Free-Tier deployments |
| **Cloudflare R2 (Opt-In)** | Optional user-enabled thumbnail cache & encrypted `UMHENCB1` DB backups | `10 GB` storage/month, `1M` Class A / `10M` Class B ops/month, `\$0` egress | Disabled by default; original media stays on user devices |

---

## 2. Built-In Quota Guardrails & Client Backoff

- `apps/cf-discovery` enforces a configurable `DAILY_REQUEST_BUDGET` (default `80,000` requests/day — leaving a `20%` safety margin below the `100,000` Workers Free-Tier ceiling).
- When the daily budget is reached, the Worker returns **`429 Too Many Requests`** with:
  - `Retry-After` header (seconds until next UTC day rollover or backoff window)
  - JSON `offline_fallback` directive instructing clients to pause cloud polling and continue over direct transports.
- Clients MUST apply exponential backoff with jitter (`5s → 15s → 60s → 300s`) on `429` or `5xx` responses.

---

## 3. Cloud-Independent Graceful Degradation

If `apps/cf-discovery` is disabled, unreachable, or quota-throttled:
1. **Direct LAN (Tier 1):** Local mDNS/SSDP discovery and direct local IP access continue working with **zero cloud dependency**.
2. **Encrypted Overlays (Tier 2):** Tailscale (`*.ts.net`), WireGuard, and Headscale endpoints continue working directly.
3. **Self-Hosted `umh-relay` (Tier 4):** Blind Noise/X25519 E2EE relay tunnels continue working independently of Cloudflare.
4. **Offline Mode:** Local `umh-node` SQLite WAL metadata and offline-cached client libraries continue operating and reconcile signed events automatically upon reconnect.
