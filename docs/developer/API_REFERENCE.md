# Universal Media Hub (UMH) — Public API Reference

This reference documents the primary REST API endpoints exposed by the Universal Media Hub Host daemon. All endpoints return JSON unless streaming media or binary data.

For an interactive explorer, visit `http://localhost:8080/docs` or consult the raw OpenAPI 3.1 specification at [`docs/api/openapi.json`](file:///g:/universalMediaHub/docs/api/openapi.json).

---

## Base URLs
- Local Daemon: `http://127.0.0.1:8080`
- API Prefix: `/api/v1`

---

## 1. System Health & Probes

| Endpoint | Method | Auth | Description |
|---|---|---|---|
| `/health` | `GET` | None | Basic health status and node identifier |
| `/health/liveness` | `GET` | None | Kubernetes container liveness probe (200 OK) |
| `/health/readiness` | `GET` | None | Kubernetes readiness probe (200 OK or 503 Service Unavailable) |
| `/metrics` | `GET` | None | Prometheus RFC 0001 text metrics exposition |
| `/api/openapi.json` | `GET` | None | Complete OpenAPI 3.1 schema specification |
| `/docs` | `GET` | None | Interactive Scalar API explorer |

---

## 2. Authentication & Session

| Endpoint | Method | Auth | Description |
|---|---|---|---|
| `/api/v1/auth/register` | `POST` | None | Register initial administrator user |
| `/api/v1/auth/login` | `POST` | None | Authenticate with credentials, returning JWT / setting session cookie |
| `/api/v1/auth/logout` | `POST` | Bearer/Cookie | Revoke current session and invalidate tokens |
| `/api/v1/auth/refresh` | `POST` | Refresh Token | Exchange refresh token for fresh access token |
| `/api/v1/auth/sessions` | `GET` | Bearer/Cookie | List active sessions across all devices |

---

## 3. Media & Playback

| Endpoint | Method | Auth | Description |
|---|---|---|---|
| `/api/v1/media` | `GET` | Bearer | Query media library with filtering, pagination, and sorting |
| `/api/v1/media/{id}` | `GET` | Bearer | Retrieve detailed metadata for a specific media item |
| `/api/v1/media/{id}/stream` | `GET` | Bearer | Stream media item (supports HTTP 206 Partial Content Range requests) |
| `/api/v1/media/{id}/hls/master.m3u8` | `GET` | Bearer | Adaptive HLS master playlist for transcoded streaming |
| `/api/v1/media/{id}/progress` | `POST` | Bearer | Update playback watch progress (timestamp, completion flag) |

---

## 4. Remote Filesystem

| Endpoint | Method | Auth | Description |
|---|---|---|---|
| `/api/v1/files/roots` | `GET` | Bearer | List configured Storage Roots |
| `/api/v1/files/browse` | `GET` | Bearer | Browse directory contents with paging, file size, and modification time |
| `/api/v1/files/download` | `GET` | Bearer | Download file or stream content |
| `/api/v1/files/upload` | `POST` | Bearer | Multipart file upload with chunking and resume support |

---

## 5. Extensibility & Plugins

| Endpoint | Method | Auth | Description |
|---|---|---|---|
| `/api/v1/plugins` | `GET` | Bearer | List installed WebAssembly plugins with status and capabilities |
| `/api/v1/plugins/{id}` | `GET` | Bearer | Retrieve plugin details, runtime stats, and supervisor health |
| `/api/v1/plugins/{id}/enable` | `POST` | Admin | Enable an installed plugin |
| `/api/v1/plugins/{id}/disable` | `POST` | Admin | Disable an installed plugin |
| `/api/v1/plugins/{id}/unquarantine` | `POST` | Admin | Reset circuit breaker and clear quarantine status |

---

## 6. Cryptographic Federation

| Endpoint | Method | Auth | Description |
|---|---|---|---|
| `/api/v1/federation/peers` | `GET` | Admin | List paired federation hubs and sync status |
| `/api/v1/federation/invitation/generate` | `POST` | Admin | Generate cryptographic time-limited federation invite |
| `/api/v1/federation/invitation/accept` | `POST` | Admin | Accept an invitation and establish Ed25519 bilateral trust |
| `/api/v1/federation/sync` | `POST` | Peer Mutual Auth | Bidirectional catalog metadata synchronization |

---

## 7. Storage Governance & Self-Healing

| Endpoint | Method | Auth | Description |
|---|---|---|---|
| `/api/v1/admin/storage/scrub` | `POST` | Admin | Trigger background bit-rot scrubber across storage roots |
| `/api/v1/admin/storage/dedup` | `GET` | Admin | Inspect content-addressed duplicate file groups |
| `/api/v1/admin/diagnostics` | `GET` | Admin | Comprehensive subsystem diagnostic report |
| `/api/v1/admin/self-healing/history` | `GET` | Admin | Audit log of self-healing daemon actions |

---

## 8. Real-Time Events (WebSocket)

- **Endpoint:** `ws://127.0.0.1:8080/ws` or `/api/v1/events`
- **Protocol:** JSON message frames:
  ```json
  {
    "event": "media.indexed",
    "timestamp": 1700000000,
    "payload": {
      "id": "med_123",
      "title": "Inception",
      "media_type": "movie"
    }
  }
  ```
