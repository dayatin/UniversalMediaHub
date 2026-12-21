# Universal Media Hub (UMH) — Root Engineering Contract

This repository houses **Universal Media Hub (UMH)**:
- **Rust Backend (`crates/`, `services/`):** `umh-host`, `umh-node`, `umh-relay`, `umh-cli`, and 17 workspace library crates.
- **Web SPA & PWA (`apps/web/`):** SvelteKit 2 + TypeScript + Tailwind CSS 3.4 PWA (`build/` embedded into `umh-host` via `rust-embed` and published globally to Cloudflare Pages).
- **Native Flutter Clients (`packages/client_core/`, `apps/mobile/`, `apps/tv/`, `apps/desktop/`):** Shared core logic driving Android Mobile, Android TV, and Windows/Linux Desktop.
- **Cloudflare & Deployment (`deploy/`, `docker/`, `packaging/`, `.github/workflows/`):** Cloudflare Pages/Workers/R2 Free Tier, Tailscale HTTPS (`tailscale serve`), Docker Compose, Kubernetes Helm v2, and OS installers.

---

## 1. Global Engineering Contracts

### A. Single-Subphase Lock
1. **Strictly ONE subphase per execution turn.** Never bundle multiple subphases together or anticipate future subphases.
2. **Pre-Flight Check:** Read the active subphase entry in [docs/ROADMAP_V2_PRODUCTION_TRACKER.md](docs/ROADMAP_V2_PRODUCTION_TRACKER.md) and load the assigned `.agents/skills/<skill>/SKILL.md` before modifying any file.
3. **Verification Gate:** Run every applicable build, lint, static-analysis, and test command required by the domain before reporting completion.
4. **Stop & Confirm:** Update `docs/ROADMAP_V2_PRODUCTION_TRACKER.md` (`Status`, `Verification Proof`, `Commit SHA`) and **STOP** to await explicit user confirmation (`PROCEED TO X.Y.Z`).

### B. Cloudflare Free-Tier & Terms of Service Invariant
- **Never** route heavy bulk video or high-bitrate media streaming bytes through public Cloudflare Tunnel hostnames (violates Cloudflare non-HTML/video CDN Terms of Service).
- **Allowed Free-Tier Edge Pattern:**
  - **Cloudflare Pages:** Static Web SPA (`apps/web/build`) + `/umh-config.json` (respect 25 MiB max single asset limit).
  - **Cloudflare Workers + KV / D1:** Zero-knowledge Hub discovery, signaling, and encrypted endpoint lookup (respect 100k requests/day Free limit).
  - **Cloudflare R2:** Bounded metadata, thumbnails, and `UMHENCB1` encrypted backups (`<= 10 GB` Free Tier, `$0` egress).
- **Media Streaming Data Plane:** Keep bulk media streams on **Tailscale HTTPS (`tailscale serve`)**, **Home Wi-Fi/LAN**, **WireGuard/Headscale**, or self-hosted **`umh-relay` E2EE** tunnels.

### C. Zero-Trust Security Invariants
- **No Wildcard CORS + Private Network Access:** Never pair wildcard origin matching (`*.pages.dev`, `*.workers.dev`, `*`) with `Access-Control-Allow-Private-Network: true`. Permit only **explicitly allowlisted origins**.
- **Physical Storage Containment:** All filesystem access and enrolled root operations **must** pass through `crates/umh-storage/src/containment.rs` (`StorageSandbox`). Never bypass canonical path resolution, OS denylist checks, or ReadOnly enforcement.
- **Host Fingerprint Confirmation:** Any remote Hub endpoint switch via `?hub=`, discovery manifest, or manual domain entry **must** display and require explicit confirmation of the host's cryptographic fingerprint (`UMH-DEV-...`).
- **No Unaudited Secrets or Vulnerable Crates:** Never commit API keys, private keys, or `.env` secrets; keep `cargo audit` and `cargo deny check` passing.

### D. Mandatory Build & Test Verification Gates
- **Rust (`crates/`, `services/`):**
  - `cargo fmt --all -- --check`
  - `cargo clippy --workspace --all-targets -- -D warnings`
  - `cargo test --workspace` (or affected crate + `umh-api` integration tests during targeted checks, full workspace at subphase gate)
  - `cargo deny check` and `cargo audit`
- **Web SPA (`apps/web/`):**
  - `npm run check` (`svelte-check`)
  - `npm run test` (`vitest run`)
  - `npm run build` (`vite build`)
- **Flutter Clients (`packages/client_core`, `apps/mobile`, `apps/tv`, `apps/desktop`):**
  - `flutter analyze` (or `dart analyze`)
  - `flutter test`

### E. Worktree Isolation Rule for Parallel Subagents
- Whenever spawning parallel subagents that edit different layers concurrently (for example, Rust backend + SvelteKit Web UI or Flutter clients), **every writing subagent MUST use an isolated Git worktree (`git worktree` / branch workspace)** so parallel workers never clobber uncommitted files or race on `target/` / build artifacts.
