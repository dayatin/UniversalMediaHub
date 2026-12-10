# Universal Media Hub (UMH)

> **Self-Hosted Personal Media Streaming, Universal Remote File Access & High-Performance Media Gateway**  
> Enterprise-grade, production-hardened, zero-cloud dependency personal media ecosystem written in Rust, SvelteKit, and Flutter.

---

## Key Highlights

- **Embedded Distribution:** Single zero-dependency self-contained executable (`umh-host`) embedding the complete SvelteKit 2 SPA bundle via `rust-embed` with pre-compressed Brotli/Gzip assets.
- **Copyleft Isolation:** Zero dynamic or static linking against LGPL/GPL libraries. FFmpeg executed in isolated child subprocesses via anonymous OS pipes (`AMB-05`, `ADR-007`).
- **Zero-Knowledge Blind Relay:** High-performance Layer 4 blind forwarding daemon (`umh-relay`) with strictly bounded 256 KB dual ring buffers (512 KB per stream) for symmetric CGNAT bypass (`NFR-SEC-002`, `NFR-RES-001`).
- **Deterministic Playback Matrix:** 4-tier decision cascade evaluating client capabilities: Direct Play (0% CPU), Direct Stream Remux (< 2% CPU), Audio Transcode (< 5% CPU), and Hardware-Accelerated Full Transcode (`ADR-006`).
- **Production Observability:** Prometheus RFC 0001 metrics at `/metrics`, Kubernetes liveness/readiness probes at `/health/liveness` and `/health/readiness`.
- **Disaster Recovery:** Atomic `.umh-bundle` container format (`b"UMHBACK1"`) protected by 256-bit BLAKE3 cryptographic checksums.

---

## Architecture & Subsystems

```
                               +----------------------------+
                               | Client Applications        |
                               | Web SPA / Desktop / Mobile |
                               +--------------+-------------+
                                              |
                          HTTPS / WSS         |
                                              v
               +---------------------------------------------------------+
               | TLS Reverse Proxy (Caddy / Nginx / Traefik)             |
               +------------------------------+--------------------------+
                                              |
                                              v
               +---------------------------------------------------------+
               | umh-host (Rust Axum HTTP & WebSocket Hub)               |
               | - SQLite Dual-Pool DB (WAL Mode)                        |
               | - Storage Studio & Bit-Rot Scrubber                     |
               | - Playback Matrix & FFmpeg Subprocess Pipeline          |
               | - Local-First AI & Wasm Plugin Sandbox                  |
               | - Cryptographic Federation Engine                       |
               +------------------------------+--------------------------+
                                              |
                                              v
               +---------------------------------------------------------+
               | umh-relay (Standalone Blind Forwarding Daemon)          |
               | - High-Availability Relay Cluster Pool                  |
               | - Nonce Replay Cache & Hub-Signed Tickets               |
               +---------------------------------------------------------+
```

---

## Quick Start

### 1. Build from Source

Prerequisites: Rust 1.85+, Node.js 20+ (for web UI assets build).

```bash
# Build the production release binaries
cargo build --release --bin umh-host --bin umh-relay

# Run the host daemon
./target/release/umh-host --bind 127.0.0.1:8080 --role PrimaryHub
```

### 2. Run with Docker Compose

```bash
docker compose up -d
```

Access the web client at `http://localhost:8080`.

---

## Documentation & Runbooks

- [**User Guide**](docs/USER_GUIDE.md) — First-run setup, login & password reset, RBAC & Root ACLs, Storage Studio, Media Player, Photo AI, Dual-Pane Files, Sharing, Mobile/TV/Desktop pairing, & Federation
- [**Configuration Guide**](docs/CONFIGURATION_GUIDE.md) — Every CLI flag, environment variable, default value, and hosting profile for `umh-host`, `umh-relay`, and `umh-cli`
- [Docker, GPU, NAS & Cloudflare Deployment Guide](docs/DEPLOYMENT_DOCKER_NAS_CLOUDFLARE.md)
- [Kubernetes Helm & HA Database Guide](docs/DEPLOYMENT_KUBERNETES_HA.md)
- [Observability, OTLP & Encrypted Backups Guide](docs/DEPLOYMENT_OBSERVABILITY_BACKUPS.md)
- [v1.0.0 Production Release Sign-Off](docs/V1_0_0_RELEASE_SIGN_OFF.md)
- [Local & Remote Walkthrough Guide](docs/WALKTHROUGH.md)
- [Disaster Recovery Runbook](docs/runbooks/DISASTER_RECOVERY.md)
- [Architecture Decision Records](docs/architecture/DECISION_RECORDS_INDEX.md)
- [Open Source License Notices](NOTICE.md)

---

## License

Universal Media Hub is dual-licensed under the **Apache-2.0** or **MIT** license at your option. See [`NOTICE.md`](file:///g:/universalMediaHub/NOTICE.md) for detailed third-party component acknowledgments.
