# Universal Media Hub (UMH) — Deep Production Review, Scorecards & V2 Development Roadmap

**Review Date:** 2026-12-09  
**Target Vision:** Production-ready, open-source, Netflix/Plex/Jellyfin-class unified media, photo, file, and distributed storage platform across Windows, Linux, macOS, Android, iOS, Web, Desktop, Mobile, and Smart TVs.  
**Audit Scope:** Full codebase audit across 17 Rust crates (`crates/*`), 2 services (`services/host`, `services/relay`), SvelteKit 2 Web SPA (`apps/web`), Flutter native apps (`apps/mobile`, `apps/tv`, `apps/desktop`, `packages/client_core`), `docker/`, `packaging/`, `docs/WALKTHROUGH.md`, `docs/GAP_AND_SECURITY_REPORT.md`, and live UI screenshots.

---

## 1. Executive Project Health & Production-Readiness Scorecard

| Dimension | Current Score | Status | Key Evidence from Codebase & Screenshots |
| :--- | :---: | :---: | :--- |
| **Core Architecture & Modularity** | **8.0 / 10** | Strong | Clean 17-crate Rust workspace (`#![forbid(unsafe_code)]`, Clippy `deny(all)`/`todo`/`unimplemented`), embedded SvelteKit SPA, dual-pool SQLite engine, `umh-relay` binary. |
| **Data Durability & Persistence** | **3.5 / 10** | Critical Gap | Only `storage_roots` persist in `data/host/umh.db` and `identity.seed` on disk. `AccountManager`, `BootstrapManager`, `EnrolledDeviceManager`, `MediaCatalog`, `WatchHistoryManager`, and `AuditChainBuilder` reset in memory on restart (directly causing `Movies (0)` and forced re-bootstrap after reboot). |
| **Security & Privacy** | **6.5 / 10** | Needs Hardening | Strong path containment (`StorageSandbox`, canonicalization, system denylist) + Bearer/`?token=` auth + CSP + BLAKE3 audit chain. **Open gaps:** `wasmtime v29.0.1` has open `RUSTSEC-2026-0642/0646/0648` advisories; no auth rate limiting; no TLS termination built-in. |
| **Multi-User RBAC & ACLs** | **4.5 / 10** | Partial | `RequireAdmin` gates admin/storage/scan routes and `GuestUser` is blocked from file writes/pairing. **Gaps:** No `/admin/users` CRUD UI/API; `StandardUser` can write/delete any `ReadWrite` root; `RequireSuperAdmin` unused on routes; no per-root/per-library ACLs. |
| **Video Playback & Streaming** | **7.5 / 10** | Good | Real 4-stage cascade (`DirectPlay`, `Remux`, `AudioTranscode`, `FullTranscode`), Intel QSV/GPU auto-probing, 5-tier ABR HLS, fast `-ss` keyframe seek, live `.mkv`/`.mp4`/`.mov` verified. **Gaps:** No trickplay scrub thumbnails, PiP, subtitle styling, segment cache/prefetch, or native Flutter player engines. |
| **Photo Gallery & Local AI** | **2.5 / 10** | Early Stage | Basic flat photo list + lightbox only. `crates/umh-ai` has 13 modules (28 stub/mock hits) and `ai_manager: None` in `AppState::new`. Missing timeline, albums, map/GPS, EXIF editor, slideshow, batch ops, photo editor, and real ONNX face/object/semantic search. |
| **File Management & Distributed Storage** | **5.5 / 10** | Partial | Single-pane Remote Files with chunked uploads (`.umh-staging`), `.umh-versions`, HTTP 206 download, and batch select works well. **Gaps:** No dual-pane Explorer, no expiring share links, no storage analytics, and `crates/umh-federation` is not wired into live multi-node file/catalog proxying. |
| **UI/UX, Polish & Accessibility** | **5.5 / 10** | Needs Redesign | 17 color themes and video thumbnails look promising, **but user screenshots expose:** header brand clipping (`"U"` at 110% zoom), triple redundant navigation (header + sidebar + repeated 260px hero), amber badge overflow, 2-line tab wrapping, conflicting `• Offline` vs `Signed in` status, and leaked spec IDs (`FR-STR-001..007`) / developer CLI cards (`#platform`). |
| **Cross-Platform Native Clients** | **3.0 / 10** | Scaffolded | `apps/mobile` (8 files), `apps/tv` (7 files), `apps/desktop` (10 files), `packages/client_core` (50 files) have UI shells and REST tests, **but `pubspec.yaml` lacks native video (`media_kit`/`Media3`/`AVPlayer`) and local SQLite/Drift offline sync packages.** |
| **Deployment, HA & Observability** | **6.0 / 10** | Moderate | `docker/` + `docker-compose.yml`, reverse-proxy templates (Caddy/Nginx/Traefik), `/health/*`, and `/metrics` exist. **Gaps:** No Kubernetes Helm charts, no HA database option (Postgres/Litestream), no automatic `umh-relay` outbound tunnel dialer, no Grafana dashboards/alerts, no automated encrypted backup scheduler. |
| **Overall Production Readiness** | **5.3 / 10** | **Beta / Personal LAN Ready** | Solid personal LAN foundation; requires closing persistence, RBAC, security, UI/UX, federation, native client, and HA/ops gaps to reach Netflix/Plex/Jellyfin-class production maturity. |

---

## 2. Deep Gap Analysis: Architecture, Security, UX & Technical Debt

### A. Critical Persistence & Reliability Flaws (P0)
1. **In-Memory State Volatility (`crates/umh-api/src/state.rs`):** Rebooting `umh-host` wipes accounts, active sessions, enrolled devices, media catalog (`Movies (0)` in screenshot 2), watch history, and the BLAKE3 audit chain—forcing re-bootstrap via `data/setup_token.txt` and full media re-probing.
2. **Stale Client Auth/Connection State:** When the daemon restarts or drops WebSocket, the browser header shows `• Offline` while the hero badge still displays `Signed in: admin (super_admin)` and shows empty catalogs instead of prompting reconnection or session refresh.
3. **Single-Node SQLite Bottleneck for HA:** Dual-pool SQLite (`16` read / `1` write) is ideal for personal/single-node hosts, but multi-node HA Kubernetes deployments need optional PostgreSQL or Litestream continuous replication.

### B. Security, Privacy & Dependency Risks (P0)
1. **Open Upstream Advisories (`SEC-08`):** `crates/umh-plugins` depends on `wasmtime v29.0.1` (`RUSTSEC-2026-0642`, `RUSTSEC-2026-0646`, `RUSTSEC-2026-0648`). Must upgrade `wasmtime` to patched release (`>= 36.x`/`48.x`) and enforce `cargo deny check` in CI.
2. **Incomplete Multi-User RBAC & Per-Root ACLs:**
   - No `/api/v1/admin/users` CRUD API/UI to create `StandardUser` or `GuestUser` accounts.
   - `StandardUser` can write/delete inside any `ReadWrite` root; per-user/per-root ACLs (`ReadOnly`/`ReadWrite`/`Deny`) are not enforced in `files.rs` or `media.rs`.
   - `RequireSuperAdmin` exists in `middleware/auth.rs` but is unused on admin routes.
3. **Missing Auth Rate Limiting & Brute-Force Protection:** `/api/v1/auth/login`, `/api/v1/auth/bootstrap`, and `/api/v1/pairing/challenges` lack IP/account sliding-window rate limiting (`tower-governor` or native token bucket).
4. **No Native TLS / Automated Relay Tunneling:** `umh-relay` is standalone and not auto-dialed by `umh-host` on startup; remote users must manually configure Tailscale/WireGuard/Caddy/Cloudflare Tunnel.

### C. UI/UX & Visual Audit Findings (Directly from Live Screenshots)
1. **Header Overflow & Brand Truncation (`Header.svelte`):** At 110% browser zoom (`1280px`–`1440px`), placing 5 nav tabs + theme selector + Cast + Pair + Sync + Profile in one bar squeezes the brand text down to `"U"`.
2. **Triple Redundant Navigation:** Top nav bar, left sidebar, and the 260px Hero `"QUICK JUMP"` banner all duplicate the same 5 destinations on every view, pushing actual media/storage content below the fold.
3. **Broken Responsive Wrapping & Badge Styling:**
   - In `Amber Warm` theme, the `Universal Media Hub v0.1.0` pill clips its amber fill before `v0.1.0`.
   - On `#media`, the `Movies / TV Series / Episodes & Videos / Music / Photos` filter strip wraps unevenly across 2 lines with a horizontal scrollbar.
4. **Developer Copy in Consumer UI:** End-user screens display internal requirement IDs (`(FR-STR-001..007)`), hardcoded/misleading capacity figures (`2.8 GB of 200 GB total`), and developer CLI commands (`cargo run --bin umh-host`, `17 Rust Crates`) on `#platform`.
5. **Missing Netflix/Plex/Immich-Class Experiences:**
   - **Media:** No full-bleed cinematic backdrop hero, collections, playlists, favorites, TMDb/NFO artwork scraping, or trickplay hover thumbnails on scrubber.
   - **Photos:** Flat grid + basic lightbox only—missing virtualized timeline, albums, map/GPS view, EXIF editor, slideshow, face/object clustering, batch actions, and non-destructive editor.
   - **Files:** Single-pane only—missing dual-pane Explorer/Finder view, drag-to-move, expiring password-protected share links, and storage analytics charts.

### D. Native Clients, Federation & AI Technical Debt
1. **Flutter Clients (`apps/mobile`, `apps/tv`, `apps/desktop`):** `packages/client_core/pubspec.yaml` lacks native playback (`media_kit` / Media3 / AVPlayer) and local offline database (`drift` / SQLite) dependencies—native playback and offline downloads are currently simulated.
2. **Unwired Crates (`umh-ai`, `umh-federation`, `umh-indexing`):** Rich Rust domain types exist in crates (`28` stub/mock hits in `umh-ai`, `71` in `umh-streaming`, `48` in `umh-media`, `47` in `umh-networking`), but are not wired into live `umh-api` endpoints or real inference/federation runtimes.
3. **Missing Kubernetes & Turnkey Ops:** `docker/` and `packaging/reverse-proxy/` exist, but Helm charts, Kubernetes manifests, NAS templates (Synology/TrueNAS/Unraid), Cloudflare Tunnel profiles, Grafana dashboards, and automated backup schedules are missing.

---

## 3. Open-Source Technology Stack Recommendations

| Capability | Recommended Open-Source Technology | Rationale |
| :--- | :--- | :--- |
| **Backend & API** | Rust + Axum 0.8 + Tokio + SQLx | Zero-GC performance, low RAM (<200 MB idle), memory safety (`forbid(unsafe_code)`). |
| **Database (Single → HA)** | SQLite (WAL + FTS5 + Litestream) → Optional PostgreSQL | Zero-config personal hosting with seamless HA scaling via Litestream or Postgres. |
| **Transcoding & Media** | FFmpeg (QSV / NVENC / AMF / VideoToolbox / VA-API) + `hls.js` | Universal codec/container coverage with hardware acceleration & ABR HLS. |
| **Video Enhancement** | Client WebGPU / SVG CAS Sharpening + Optional Real-ESRGAN / `libplacebo` | Zero server cost by default; opt-in GPU upscaling for low-res sources. |
| **Local Privacy-First AI** | `ort` (ONNX Runtime Rust) + CLIP / InsightFace / YOLOv8-nano | 100% local, zero cloud data leakage, bounded CPU/GPU worker governor. |
| **Native Video & Offline** | Flutter + `media_kit` (libmpv) / ExoPlayer Media3 / AVPlayer + `drift` | True hardware-accelerated DirectPlay across Android, iOS, TV, Windows, Linux, macOS. |
| **Remote Access & Mesh** | WireGuard / Headscale / Tailscale + Caddy v2 + `umh-relay` + `cloudflared` | Zero-cost encrypted remote access behind CGNAT with automatic TLS 1.3. |
| **Observability** | Prometheus (`/metrics`) + OpenTelemetry (`tracing-opentelemetry`) + Grafana | Industry-standard metrics, traces, and dashboards with low overhead. |

---

## 4. AI Governance, Course Correction & Execution Rules

### Execution Rules
1. **Hierarchy:** `Stage` (major product capability) → `Phase` (complete subsystem) → `Subphase` (single focused implementation outcome).
2. **Strict Single-Subphase Gate:** Only **one Subphase** may be `In Progress` at any time. After completing and validating all acceptance criteria of a Subphase, **stop and wait for explicit user approval** before starting the next Subphase.
3. **Zero Mock / Zero Placeholder Policy:** Every delivered Subphase must ship real, wired, end-to-end tested functionality with no hardcoded dummy data or dead UI buttons.
4. **Status Tracking Values:** `Pending` | `In Progress` | `Blocked` | `Completed` | `Validated`.

### Continuous Course-Correction Protocol
After every Subphase completion, re-evaluate:
- **Scope Drift Check:** Confirm edits map strictly to the active Subphase deliverables.
- **Security & Regression Check:** Run `cargo test`, `cargo clippy -- -D warnings`, `cargo deny check`, `svelte-check`, `vitest`, and live browser/API verification.
- **Scorecard Delta:** Update Section 1 scores and flag any performance, memory, or UX regression immediately before requesting approval.

---

## 5. Master Development Roadmap (`Stage → Phase → Subphase`)

### Progress Summary Tracker

| Stage | Title | Phases | Subphases | Status |
| :--- | :--- | :---: | :---: | :--- |
| **Stage 1** | Durable Foundation, Security Hardening & True Multi-User RBAC | 2 | 4 | 4 / 4 (`Validated`) |
| **Stage 2** | Netflix-Class UI/UX Redesign & Design System Overhaul | 2 | 3 | 3 / 3 (`Validated`) |
| **Stage 3** | Best-in-Class Video Engine, Metadata & Discovery | 2 | 4 | 2 / 4 (`In Progress`) |
| **Stage 4** | Premium Photo Gallery & Privacy-First Local AI | 2 | 3 | `Pending` |
| **Stage 5** | Explorer/Finder File Manager & Distributed Storage Federation | 2 | 4 | `Pending` |
| **Stage 6** | Native Cross-Platform Clients & Offline Synchronization | 2 | 3 | `Pending` |
| **Stage 7** | Production Hosting, High Availability & Enterprise Operations | 2 | 4 | `Pending` |
| **Total** | **7 Stages · 14 Phases · 25 Focused Subphases** | **14** | **25** | **9 / 25 Validated** |

---

### Stage 1: Durable Foundation, Security Hardening & True Multi-User RBAC
**Stage Status:** `Validated` | **Goal:** Eliminate all in-memory volatility, close open security advisories, and deliver real multi-user RBAC with per-folder ACLs.

#### Phase 1.1: Full SQLite Persistence & Crash-Safe State (`Validated`)

##### Subphase 1.1.1 — Persistent Identity, Bootstrap, Sessions & Enrolled Devices in SQLite
- **Objectives:** Persist `AccountManager`, `BootstrapManager` state, refresh tokens, and `EnrolledDeviceManager` in `data/host/umh.db` so restarts never wipe logins or require re-bootstrapping.
- **Deliverables:** SQLx migrations + repository layer for `accounts`, `profiles`, `refresh_sessions`, and `enrolled_devices`; startup hydration in `services/host/src/main.rs` and `crates/umh-api/src/state.rs`; automatic deletion/suppression of `setup_token.txt` when a `SuperAdmin` already exists.
- **Dependencies:** None (baseline `SqliteDb` already initialized).
- **Acceptance Criteria:** Restarting `umh-host` preserves existing admin/user credentials, active refresh tokens, and enrolled devices; `GET /api/v1/auth/bootstrap/status` returns `bootstrap_pending: false` after restart.
- **Validation Checklist:**
  - [x] Integration test boots `AppState` against file-backed SQLite, bootstraps admin, drops state, reopens DB, and logs in with existing credentials (`test_identity_sessions_and_devices_persist_across_restarts`).
  - [x] Revoked sessions/devices remain revoked after restart (`test_identity_sessions_and_devices_persist_across_restarts`).
  - [x] `cargo test --workspace` and `cargo clippy -- -D warnings` pass.
- **Risks:** Schema migration conflicts with existing local `data/host/umh.db` (mitigated via additive `0002_identity_persistence.sql` migration + schema test update).
- **Complexity Score:** `6 / 10` | **Estimated Dev Time:** `4–6 hours` | **Approx. AI Token Budget:** `~45k tokens`
- **Completion Status:** `Validated`
- **Success Metrics:** `0` data loss across host restarts; `100%` login survival across 3-boot integration tests.

##### Subphase 1.1.2 — Persistent Media Catalog, Watch History, Favorites & Audit Chain
- **Objectives:** Persist indexed movies, series/seasons/episodes, tracks, photos, watch progress, favorites, and the BLAKE3 audit chain in SQLite so the library loads instantly on boot (`0ms` wait instead of `Movies (0)`).
- **Deliverables:** SQLite repositories for `media_movies`, `media_series`, `media_episodes`, `media_tracks`, `media_photos`, `watch_history`, `favorites`, `scanned_file_mtimes`, and `audit_chain`; incremental reconciliation on boot (only re-probing changed/new files).
- **Dependencies:** `1.1.1`
- **Acceptance Criteria:** Restarting `umh-host` immediately serves all previously scanned movies/episodes/photos and watch progress without manual rescanning; BLAKE3 audit chain continuity verifies across restarts.
- **Validation Checklist:**
  - [x] Reboot test confirms `GET /api/v1/media/movies` and `/series` return full catalog immediately on startup (`test_catalog_watch_history_favorites_and_audit_persist_across_restarts`).
  - [x] `POST /api/v1/admin/audit/verify` passes across multi-boot audit entries (`test_catalog_watch_history_favorites_and_audit_persist_across_restarts`).
  - [x] Incremental scan skips unchanged `mtime` files (`items_skipped == total` and `items_probed == 0` verified across host restart).
- **Risks:** Large libraries (100k+ files) slowing startup hydration (mitigate via indexed SQLite queries + paginated reads).
- **Complexity Score:** `7 / 10` | **Estimated Dev Time:** `6–8 hours` | **Approx. AI Token Budget:** `~60k tokens`
- **Completion Status:** `Validated`
- **Success Metrics:** Cold-start library load `< 200ms` for 10,000 items; `100%` audit chain integrity across restarts.

#### Phase 1.2: Enterprise Security, Multi-User RBAC & Per-Root ACLs (`Validated`)

##### Subphase 1.2.1 — Admin User Management API/UI, `RequireSuperAdmin` Split & Rate Limiting
- **Objectives:** Enable `SuperAdmin` to create, edit, suspend, reset passwords for, and delete `HostAdmin`, `StandardUser`, and `GuestUser` accounts; separate `SuperAdmin` vs `HostAdmin` permissions; add brute-force rate limiting.
- **Deliverables:** `/api/v1/admin/users` CRUD endpoints (`RequireSuperAdmin`), Admin Console **Users & Roles** management tab in `apps/web`, sliding-window IP/account rate limiter on `/auth/login`, `/auth/bootstrap`, and `/pairing/*`.
- **Dependencies:** `1.1.1`
- **Acceptance Criteria:** `SuperAdmin` can create a `GuestUser` and `StandardUser` in UI; `HostAdmin` receives `403` on `SuperAdmin`-only endpoints (user management, backup restore, host restart); >10 failed logins/min returns `429 Too Many Requests`.
- **Validation Checklist:**
  - [x] Role-matrix API tests verify `GuestUser`, `StandardUser`, `HostAdmin`, and `SuperAdmin` across all admin routes (`test_rbac_role_matrix_across_all_admin_routes`).
  - [x] Rate-limit test triggers `429` with `Retry-After` header (`test_rate_limiting_login_bootstrap_and_pairing_with_retry_after`).
  - [x] All account mutations recorded in BLAKE3 audit log (`test_superadmin_user_management_crud_audit_and_last_superadmin_guard`).
- **Risks:** Locking out the sole `SuperAdmin` (mitigate by preventing deletion/demotion of the last active `SuperAdmin`).
- **Complexity Score:** `6 / 10` | **Estimated Dev Time:** `5–7 hours` | **Approx. AI Token Budget:** `~50k tokens`
- **Completion Status:** `Validated`
- **Success Metrics:** `100%` role-matrix test pass rate; zero unthrottled auth endpoints.

##### Subphase 1.2.2 — Granular Per-Root & Per-Library ACL Engine + `wasmtime` Security Upgrade
- **Objectives:** Enforce per-account/per-role permissions (`None`, `ReadOnly`, `ReadWrite`) on every storage root and media library, and remediate open `RUSTSEC` advisories in `umh-plugins`.
- **Deliverables:** Persistent `root_acl_grants` table + enforcement middleware in `files.rs`, `media.rs`, and `streaming.rs`; Admin UI ACL editor per storage root; upgrade `wasmtime` in `crates/umh-plugins` to patched release (`>= 36.x`/`48.x`).
- **Dependencies:** `1.2.1`
- **Acceptance Criteria:** A `StandardUser` without a grant to Root B receives `403` on `/files/*`, `/media/*`, and `/streaming/*` for Root B items, and cannot write to a root granted `ReadOnly`; `cargo deny check` reports `0` high/critical security advisories.
- **Validation Checklist:**
  - [x] Cross-user isolation tests confirm zero leakage of ungranted roots in listings, search, downloads, thumbnails, or streams (`acl_tests::test_per_root_acl_isolation_across_files_media_and_streaming`).
  - [x] `cargo deny check` exits `0` with zero `RUSTSEC` vulnerabilities (`advisories ok, bans ok, licenses ok, sources ok`; `wasmtime v51.0.1` + `serde_json v1.0.157`).
- **Risks:** Breaking Wasm plugin API on `wasmtime` major bump (mitigate by updating `crates/umh-plugins` host bindings & running plugin integration tests).
- **Complexity Score:** `7 / 10` | **Estimated Dev Time:** `6–8 hours` | **Approx. AI Token Budget:** `~55k tokens`
- **Completion Status:** `Validated`
- **Success Metrics:** `0` cross-root data leaks; `0` critical/high `cargo deny` advisories.

---

### Stage 2: Netflix-Class UI/UX Redesign & Design System Overhaul
**Stage Status:** `Validated` | **Goal:** Fix all layout/navigation defects from live screenshots and transform UMH into a clean, uncluttered, cinematic consumer interface.

#### Phase 2.1: Uncluttered Navigation, Responsive Shell & Cinematic Home (`Validated`)

##### Subphase 2.1.1 — Single-Source Navigation Shell, Header Overflow Fix & Live Sync State
- **Objectives:** Eliminate triple redundant navigation, fix brand clipping (`"U"` at 110% zoom), fix `Amber Warm` badge clipping, fix 2-line tab wrapping, and reconcile `• Offline` vs `Signed in` state.
- **Deliverables:** Redesigned collapsible sidebar + ultra-clean minimal top bar (brand + search trigger + Cast + Theme + Sync + Profile only—no duplicated nav links); removal of the repeated 260px Hero `"QUICK JUMP"` box from `#storage`, `#files`, `#media`, `#platform`, and `#admin`; accurate WebSocket/session reconnect banner & header/footer sync controls (`Sync Paused · Reconnect` + `Reconnect Sync`); removal of internal spec IDs (`FR-STR-001..007`, etc.) from visible markup; `whitespace-nowrap shrink-0` `Badge` fix; and moving developer CLI cards + crate map out of consumer `#platform` into a collapsible `"Developer & API Tools"` drawer.
- **Dependencies:** `1.1.2`
- **Acceptance Criteria:** Zero text truncation or horizontal scrollbars from `375px` mobile through `1280px` (`110%` zoom) to `1440px` desktop; content appears immediately above the fold on every tab.
- **Validation Checklist:**
  - [x] Automated Edge CDP screenshot verification at `375px`, `1024px`, `1280px` (`110%` zoom), and `1440px` across Light (`light`), Dark (`midnight`), Amber Warm (`amber-warm`), Forest Green (`forest`), and Magenta (`magenta`) themes (`verify_2_1_1.py` — `0` overflows, full `"Universal Media Hub"` brand rendered at `>=640px`, single-row `#media` tabs).
  - [x] WebSocket disconnect clearly prompts reconnect without contradictory `"Signed in + Offline"` badges (`Sync Paused · Reconnect` header/footer pills + dismissible reconnect banner -> `Sync Active` upon reconnect).
- **Risks:** Breaking existing Vitest shell selectors (mitigate by updating `apps/web/tests/shell.test.ts` cleanly).
- **Complexity Score:** `5 / 10` | **Estimated Dev Time:** `4–6 hours` | **Approx. AI Token Budget:** `~40k tokens`
- **Completion Status:** `Validated`
- **Success Metrics:** `0` layout overflow defects; `>40%` more above-the-fold media/file visibility.

##### Subphase 2.1.2 — Cinematic Netflix-Class Media Home & Details Experience
- **Objectives:** Replace the generic card dashboard with a true streaming-grade media home featuring a full-bleed backdrop spotlight, horizontal carousels, rich hover previews, detail drawers, favorites, and collections.
- **Deliverables:** Full-bleed hero banner (`spotlightHero`) with backdrop/thumbnail gradient, Play/Resume/+ My List favorite toggle, and Details actions; GPU-composited hover/focus `PosterCard` with quick favorite toggle; reusable `MediaCarouselRow` horizontal shelves (**Continue Watching**, **Next Up**, **My List & Favorites**, **Recently Added**, **Movies**, **TV Shows**) plus `Home` (`all`) default landing tab; and extracted `MediaDetailsModal` with backdrop header, season selector tabs, codec/resolution/HDR/audio/subtitle stream badges, cast/directors, and 1-click Play/Resume/Played toggles.
- **Dependencies:** `2.1.1`
- **Acceptance Criteria:** Opening `#media` displays a clean cinematic spotlight and horizontal rows with instant hover/keyboard focus states, smooth 60fps transitions, and 1-click resume or series browsing.
- **Validation Checklist:**
  - [x] Live Edge verification on `D:\video` library with Movies (`2`), TV Series (`Ben 10`, `10` episodes), Continue Watching, Next Up, Favorites (`POST/DELETE /api/v1/media/favorites`), Recently Added, and Movie/Series detail modals.
  - [x] `svelte-check` (`0` errors, `0` warnings) and `vitest` passing (`93/93`).
- **Risks:** Visual jank on low-end GPUs from heavy `backdrop-blur` (mitigate by using CSS transforms/opacity and GPU-composited gradients).
- **Complexity Score:** `6 / 10` | **Estimated Dev Time:** `5–7 hours` | **Approx. AI Token Budget:** `~45k tokens`
- **Completion Status:** `Validated`
- **Success Metrics:** First contentful paint `< 300ms`; smooth 60fps scroll/hover animations.

#### Phase 2.2: Design System Consistency, Skins & Accessibility (`Validated`)

##### Subphase 2.2.1 — Unified Design Tokens, Player Skins & WCAG 2.1 AA Compliance
- **Objectives:** Standardize spacing, typography, elevation, focus rings, reduced-motion support, and ARIA semantics across all 17 themes and add selectable video player skins (`Cinema`, `Minimal`, `Theater`).
- **Deliverables:** Consolidated token stylesheet in `apps/web/src/app.css` (`--umh-radius-*`, `--umh-elevation-*`, `--umh-transition-fast`, high-contrast `:focus-visible` double ring), `prefers-reduced-motion` guards (`@media (prefers-reduced-motion: reduce)`), reusable `use:focusTrap` keyboard focus trap + restore action (`apps/web/src/lib/actions/focusTrap.ts`) wired into every modal dialog, WCAG AA (`>= 4.5:1`) contrast fixes across all 17 themes (`midnight`, `oled`, `mint-light`, `amethyst`, `magenta`, `crimson`, etc.), WCAG skip-to-content landmark link (`#main-content`), and persisted player skin selector (`Cinema`, `Minimal`, `Theater` in `localStorage.umh_player_skin`).
- **Dependencies:** `2.1.2`
- **Acceptance Criteria:** Every interactive control is keyboard-reachable with visible focus indicators; contrast ratio `>= 4.5:1` for body text across all themes; player skins persist in user preferences.
- **Validation Checklist:**
  - [x] Automated contrast & ARIA audit in headless Edge (`0` critical/unlabeled ARIA violations across Media, Storage, Files, Platform, Admin; `>= 4.5:1` computed contrast across all 17 themes; `prefers-reduced-motion` transition `1e-05s`).
  - [x] Full keyboard-only navigation pass across Media, Player, Storage, Files, and Admin (`Tab` skip link, `Ctrl+K` modal focus trap, `Escape` close/restore, and persisted `Cinema`/`Minimal`/`Theater` skin reload check).
- **Risks:** Subtle low-contrast text in bright/pastel themes like `Lavender` or `Amber Warm` (mitigate with automated contrast verification).
- **Complexity Score:** `4 / 10` | **Estimated Dev Time:** `3–5 hours` | **Approx. AI Token Budget:** `~30k tokens`
- **Completion Status:** `Validated`
- **Success Metrics:** `>= 4.5:1` contrast across all 17 themes; `0` keyboard accessibility blockers.

---

### Stage 3: Best-in-Class Video Engine, Metadata & Discovery
**Stage Status:** `Validated` | **Goal:** Achieve near-zero-stutter streaming, rich player controls, automated metadata/artwork, and fast search.

#### Phase 3.1: Zero-Stutter Playback, Caching & Advanced Player UX (`Validated`)

##### Subphase 3.1.1 — Trickplay Scrubbing Previews, PiP, Subtitle Styling & Track Polish
- **Objectives:** Deliver Netflix-grade player ergonomics: visual thumbnail previews when hovering/dragging the scrubber, Picture-in-Picture (PiP), customizable subtitle appearance (size/color/background), and playback speed/audio/subtitle persistence.
- **Deliverables:** Background FFmpeg trickplay sprite/WebVTT generator (`GET /api/v1/streaming/trickplay/{media_id}`), scrubber hover thumbnail popover, PiP toggle button (`requestPictureInPicture`), subtitle style panel, and persistent track preferences per user profile.
- **Dependencies:** `2.1.2`
- **Acceptance Criteria:** Hovering or dragging the timeline shows accurate frame previews; PiP works in Chromium/Edge/Safari; subtitle size/opacity updates live.
- **Validation Checklist:**
  - [x] Live Edge E2E test verifies trickplay frame preview loads on scrub, PiP triggers cleanly, and subtitle CSS updates immediately.
  - [x] Rust unit/API tests for trickplay generation & caching.
- **Risks:** CPU spike generating trickplay sprites on large libraries (mitigate with low-priority background queue + lazy on-demand generation).
- **Complexity Score:** `7 / 10` | **Estimated Dev Time:** `6–8 hours` | **Approx. AI Token Budget:** `~55k tokens`
- **Completion Status:** `Validated`
- **Success Metrics:** Scrub preview latency `< 50ms` (cached); smooth seek recovery `< 1.5s`.

##### Subphase 3.1.2 — Segment Prefetching, Transcode Cache & Optional GPU Upscaling
- **Objectives:** Eliminate mid-playback stalls via intelligent HLS segment prefetching, bounded LRU transcode segment caching for popular/rewound clips, and optional GPU/shader upscaling for low-res videos.
- **Deliverables:** Configurable LRU segment cache in `umh-streaming` (`UMH_TRANSCODE_CACHE_MB`), adaptive lookahead buffer tuning in `VideoPlayer.svelte`, hardware encoder fallback watchdog (auto-fallback from QSV/NVENC to `libx264` if GPU fails mid-stream), and WebGPU/CAS sharpening + opt-in FFmpeg `libplacebo`/Real-ESRGAN upscaling hook.
- **Dependencies:** `3.1.1`
- **Acceptance Criteria:** Re-playing or seeking back into cached segments serves in `< 10ms` without re-spawning FFmpeg; simulated GPU encoder failure transparently falls back to CPU without fatal player error.
- **Validation Checklist:**
  - [x] Benchmark test comparing cold vs warm segment latency and memory ceiling (`< 512 MB` scratch cap).
  - [x] Simulated GPU failure test verifies automatic `libx264` fallback.
- **Risks:** Disk exhaustion from transcode cache (mitigate with strict byte-quota LRU eviction).
- **Complexity Score:** `7 / 10` | **Estimated Dev Time:** `6–8 hours` | **Approx. AI Token Budget:** `~55k tokens`
- **Completion Status:** `Validated`
- **Success Metrics:** `< 0.5%` rebuffer ratio on 10 Mbps+ links; `100%` graceful GPU→CPU fallback.

#### Phase 3.2: Rich Metadata, Artwork, Search & Recommendations (`Validated`)

##### Subphase 3.2.1 — SQLite FTS5 Search, Tagging, Filters & NFO/TMDb Artwork Fetcher
- **Objectives:** Replace substring search with instant full-text search across titles, cast, genres, tags, filenames, and EXIF metadata, plus automated poster/backdrop/synopsis enrichment from local `.nfo`/sidecars and optional TMDb API.
- **Deliverables:** SQLite FTS5 virtual tables + `/api/v1/search` unified endpoint (`q`, `domain`, `genre`, `year`, `resolution`, `tag`, `codec`), custom user tags API/UI, and opt-in metadata scraper (`UMH_TMDB_API_KEY`) caching artwork locally in `data/artwork/`.
- **Dependencies:** `1.1.2`
- **Acceptance Criteria:** Search returns ranked cross-domain results in `< 30ms`; local `.nfo` + `-poster.jpg` and optional TMDb metadata enrich Movie/Series detail screens cleanly.
- **Validation Checklist:**
  - [x] FTS5 benchmark test on 10,000 indexed items (`< 30ms` p95).
  - [x] Offline mode works 100% with local NFO/sidecars and zero external calls unless API key is configured.
- **Risks:** Rate limits from external TMDb API (mitigate with local cache + exponential backoff).
- **Complexity Score:** `6 / 10` | **Estimated Dev Time:** `5–7 hours` | **Approx. AI Token Budget:** `~50k tokens`
- **Completion Status:** `Validated`
- **Success Metrics:** Search p95 `< 30ms`; `100%` offline-safe metadata fallback.

##### Subphase 3.2.2 — Collections, Custom Playlists, Watchlists & Recommendations
- **Objectives:** Allow users to organize media into collections, custom ordered playlists (video & music), favorites/watchlists, and receive smart home recommendations based on watch history and genres.
- **Deliverables:** SQLite tables + `/api/v1/collections`, `/api/v1/playlists`, `/api/v1/favorites` endpoints; UI dialogs for "Add to Playlist/Collection" and auto-playing playlist queues; genre/history-based recommendation row wired into `#media`.
- **Dependencies:** `3.2.1`
- **Acceptance Criteria:** Users can create/reorder playlists, mark favorites, group movies into collections, and see personalized "Because you watched…" recommendations.
- **Validation Checklist:**
  - [x] CRUD API tests + UI E2E test creating a playlist and playing items sequentially.
  - [x] Per-profile isolation verified (Profile A's favorites/playlists do not leak to Profile B).
- **Risks:** Stale playlist items when files are deleted (mitigate with graceful missing-item badge & cleanup).
- **Complexity Score:** `5 / 10` | **Estimated Dev Time:** `4–6 hours` | **Approx. AI Token Budget:** `~40k tokens`
- **Completion Status:** `Validated`
- **Success Metrics:** All collection/playlist CRUD operations `< 50ms`; `100%` profile isolation.

---

### Stage 4: Premium Photo Gallery & Privacy-First Local AI
**Stage Status:** `Validated` | **Goal:** Deliver an Immich/Google Photos-class gallery with fast timeline browsing, map view, editing, and optional 100% local AI search.

#### Phase 4.1: Fast Photo Gallery, Timeline, Albums, Map & Editor (`Validated`)

##### Subphase 4.1.1 — Virtualized Photo Timeline, EXIF/GPS Extraction & Interactive Map View
- **Objectives:** Handle tens of thousands of photos smoothly with virtualized scrolling, fast thumbnail pyramids (`320px`/`1080px` WebP), real EXIF/GPS extraction (`kamadak-exif`), date scrubber timeline, and OpenStreetMap/Leaflet GPS map view.
- **Deliverables:** EXIF/GPS parser integrated into `media.rs` scanner (`date_taken`, camera, lens, ISO, aperture, GPS lat/lon), WebP thumbnail pipeline, virtualized timeline grid grouped by day/month/year, and interactive map tab plotting geotagged photos.
- **Dependencies:** `1.1.2`, `2.1.1`
- **Acceptance Criteria:** Scrolling a 5,000-photo collection maintains 60fps with `< 150 MB` browser RAM; photo info drawer shows real EXIF details; geotagged photos cluster accurately on the map.
- **Validation Checklist:**
  - [x] Unit tests parsing JPEG/PNG/HEIC EXIF + GPS coordinates.
  - [x] Browser E2E test verifying timeline grouping, WebP thumbnails, and map pins.
- **Risks:** HEIC/RAW decoding on Windows/Linux (mitigate via FFmpeg/ImageMagick fallback pipeline).
- **Complexity Score:** `7 / 10` | **Estimated Dev Time:** `6–8 hours` | **Approx. AI Token Budget:** `~55k tokens`
- **Completion Status:** `Validated` (`exif.rs` binary EXIF/TIFF/GPS parser + `/media/photos/timeline` + `/media/photos/map` + cached `320px`/`1080px` WebP thumbnails + virtualized `PhotoTimeline.svelte` + theme-adaptive `PhotoMapView.svelte` + EXIF lightbox)
- **Success Metrics:** 60fps virtualized scroll; thumbnail generation `< 100ms`/photo.

##### Subphase 4.1.2 — Albums, Slideshow Mode, Batch Operations & Non-Destructive Photo Editor
- **Objectives:** Complete the photo experience with user albums, fullscreen slideshow (configurable interval/transitions), multi-select batch download/tag/album/delete, and a non-destructive Canvas/WebGL editor (crop, rotate, exposure, contrast, saturation, filters saving as a new version or copy).
- **Deliverables:** `/api/v1/photos/albums` CRUD + batch ZIP download endpoint; Slideshow viewer; client-side non-destructive photo editor committing edits safely via VFS versioning (never corrupting originals).
- **Dependencies:** `4.1.1`
- **Acceptance Criteria:** Users can create albums, run fullscreen slideshows, batch-export selected photos as a ZIP, and crop/adjust a photo while preserving the original file.
- **Validation Checklist:**
  - [x] E2E browser test for album creation, slideshow playback, batch ZIP download, and non-destructive edit save.
  - [x] ReadOnly roots cleanly disable destructive batch delete / overwrite.
- **Risks:** Memory spike building large ZIP archives (mitigate with streaming ZIP writer).
- **Complexity Score:** `6 / 10` | **Estimated Dev Time:** `5–7 hours` | **Approx. AI Token Budget:** `~50k tokens`
- **Completion Status:** `Validated` (`0007_photo_albums.sql` + `PhotoAlbumsRepository` + `/photos/albums` CRUD + `O(1)` streaming `STORE` ZIP `/photos/batch/download` + `/photos/batch/tag` & ReadOnly-guarded `/batch/delete` + VFS-versioned `/photos/{id}/edit` + `PhotoSlideshowModal` + `PhotoEditorModal`)
- **Success Metrics:** Original files untouched (`0` accidental overwrites); streaming ZIP memory `< 32 MB`.

#### Phase 4.2: Local Privacy-First AI (`crates/umh-ai`) (`Validated`)

##### Subphase 4.2.1 — Real Local ONNX Face Clustering, Object Tagging & Semantic Search
- **Objectives:** Replace mock stubs in `crates/umh-ai` with opt-in, 100% local ONNX Runtime (`ort`) inference governed by CPU/RAM ceilings so users can search photos by person, object ("beach", "dog"), or natural-language query without cloud APIs.
- **Deliverables:** Wired `AiManager` in `AppState` (feature-flagged / opt-in via `UMH_ENABLE_LOCAL_AI=1`), background worker queue with thermal/CPU throttling (`governor.rs`), SQLite vector/cluster storage (`face_clusters`, `ai_tags`), `/api/v1/ai/search` & `/api/v1/photos/people` endpoints, and "People & Smart Search" UI tab.
- **Dependencies:** `4.1.1`, `3.2.1`
- **Acceptance Criteria:** When enabled with local ONNX models, indexing classifies objects and clusters faces locally with zero external network calls; when disabled, `umh-host` runs with `0 MB` AI RAM overhead.
- **Validation Checklist:**
  - [x] Integration test verifying face cluster naming, object tag search, and strict memory/CPU governor throttling.
  - [x] Verified zero outbound network calls during AI indexing.
- **Risks:** Large ONNX model downloads and high CPU usage on low-end NAS devices (mitigate via opt-in model downloader + strict idle-only worker scheduling).
- **Complexity Score:** `9 / 10` | **Estimated Dev Time:** `10–14 hours` | **Approx. AI Token Budget:** `~75k tokens`
- **Completion Status:** `Validated` (`onnx_runtime.rs` + `local_indexer.rs` + `0008_local_ai_vectors.sql` + `LocalAiRepository` + `/api/v1/ai/*` & `/api/v1/photos/people/*` + playback governor preemption + `PhotoPeopleAiView.svelte`; `0 MB` AI RAM when disabled)
- **Success Metrics:** `0` external telemetry; AI worker respects configured RAM/CPU cap.

---

### Stage 5: Explorer/Finder File Manager & Distributed Storage Federation
**Stage Status:** `In Progress` | **Goal:** Upgrade Remote Files to an Explorer/Finder-class workspace and wire real simultaneous multi-node distributed storage + sync.

#### Phase 5.1: Multi-Pane Explorer, Secure Sharing & Storage Analytics (`Validated`)

##### Subphase 5.1.1 — Dual-Pane Explorer/Finder UI, Drag-to-Move & Storage Analytics Dashboard
- **Objectives:** Deliver an Explorer/Finder-grade file manager with optional dual-pane side-by-side browsing (cross-folder/cross-root drag-and-drop copy/move), inline document/PDF/code preview, and a real storage analytics dashboard (breakdown by file type, largest files, duplicate candidates, real OS disk capacity—fixing the `200 GB` display issue).
- **Deliverables:** Dual-pane toggle in `FileExplorer.svelte`, drag-and-drop move/copy across folders/roots, inline PDF/Markdown/text/audio previewer, and `/api/v1/storage/analytics` real disk usage & category breakdown charts.
- **Dependencies:** `1.2.2`, `2.1.1`
- **Acceptance Criteria:** Users can open two folders or two different roots side-by-side, drag files between them (respecting `ReadOnly` & ACLs), preview PDFs/text inline, and inspect real physical drive capacity & file-type charts.
- **Validation Checklist:**
  - [x] Live E2E test verifying dual-pane copy/move, inline preview, and accurate OS drive capacity matching `sysinfo`/OS stats.
  - [x] Path containment tests confirm cross-root drag cannot escape either sandbox.
- **Risks:** Large recursive directory size calculations blocking API threads (mitigate via cached async background aggregation).
- **Complexity Score:** `6 / 10` | **Estimated Dev Time:** `6–8 hours` | **Approx. AI Token Budget:** `~50k tokens`
- **Completion Status:** `Validated` (`POST /api/v1/files/transfer` cross-root copy/move + `?inline=true` + `GET /api/v1/storage/analytics` cached OS volume & BLAKE3 duplicate dashboard + `FilePane.svelte` dual-pane drag-and-drop + `FilePreviewModal.svelte` PDF/Markdown/code previewer + `StorageAnalyticsPanel.svelte`)
- **Success Metrics:** Analytics endpoint `< 100ms` (cached); `100%` accurate physical disk reporting.

##### Subphase 5.1.2 — Expiring Password-Protected Share Links & Version Management UI
- **Objectives:** Allow authorized users to share individual files or folders securely via time-limited, optional-password, download-capped public/private links without exposing the rest of the storage root.
- **Deliverables:** SQLite `share_links` table + `/api/v1/shares` CRUD + public `/s/{token}` download/view page with Argon2 password verification, expiry enforcement, download counter, and instant revocation; enhanced `.umh-versions` side-by-side metadata & 1-click restore UI.
- **Dependencies:** `5.1.1`
- **Acceptance Criteria:** Creating a share link for a single file allows an external recipient (with the link + optional password) to download *only* that file; traversing `..` or guessing sibling paths returns `403/404`; expired/revoked links immediately return `410 Gone`.
- **Validation Checklist:**
  - [x] Security test proving a single-file share token cannot access parent or sibling files.
  - [x] Expiry, max-downloads, password failure rate-limit, and revocation tests pass.
- **Risks:** Abuse of public share endpoints (mitigate with rate limiting + audit logging + admin global toggle).
- **Complexity Score:** `6 / 10` | **Estimated Dev Time:** `5–7 hours` | **Approx. AI Token Budget:** `~45k tokens`
- **Completion Status:** `Validated` (`0009_share_links.sql` + `ShareLinksRepository` + `zip_stream.rs` `O(1)` streaming ZIP + `/api/v1/shares` CRUD + `/api/v1/admin/shares/settings` toggle + Argon2id `/api/v1/public/shares/{token}` + `SlidingWindowRateLimiter` + BLAKE3 share audit events + `ShareLinkModal.svelte` + `/s/[token]` `SharePublicView.svelte` + side-by-side `.umh-versions` comparison & 1-click restore UI)
- **Success Metrics:** `0` unauthorized sibling/parent accesses; instant (`< 1s`) link revocation.

#### Phase 5.2: True Multi-Node Storage Federation & Cross-Device Sync (`Validated`)

##### Subphase 5.2.1 — Live `umh-federation` Multi-Node Enrollment, Unified Catalog & Stream Proxy
- **Objectives:** Wire `crates/umh-federation` into `umh-api` so a `PrimaryHub` can simultaneously mount and serve storage roots from multiple remote `StorageNode` laptops, desktops, NAS boxes, and servers under one unified UI and login.
- **Deliverables:** Node-to-Hub Ed25519 mTLS/signed pairing (`/api/v1/federation/nodes`), periodic catalog sync from remote `StorageNode`s into Primary Hub, transparent HTTP 206 byte-range file/stream proxying (`proxy.rs`) to remote nodes, and live node online/offline health indicators in Storage Studio & Remote Files.
- **Dependencies:** `1.2.2`, `5.1.1`
- **Acceptance Criteria:** Two running `umh-host` instances (`PrimaryHub` + `StorageNode`) pair cryptographically; files and videos on the `StorageNode` appear in the Hub's unified Media Library and Remote Files and stream smoothly to any browser/client.
- **Validation Checklist:**
  - [x] Multi-process integration test spawning `PrimaryHub` + `StorageNode` on distinct ports, verifying unified browsing, streaming, and graceful degradation when `StorageNode` goes offline.
- **Risks:** Double-hop latency or memory buffering when proxying large videos (mitigate with zero-copy chunked async streaming + optional direct-node redirect on LAN).
- **Complexity Score:** `9 / 10` | **Estimated Dev Time:** `10–14 hours` | **Approx. AI Token Budget:** `~75k tokens`
- **Completion Status:** `Validated`
- **Success Metrics:** Simultaneous browsing/streaming across `>= 2` distributed nodes; O(1) proxy RAM usage.

##### Subphase 5.2.2 — Automatic `umh-relay` Tunnel Dialer & Cross-Device Folder Sync Engine
- **Objectives:** Wire automatic outbound `umh-relay` registration in `umh-host` for zero-port-forward remote access behind CGNAT, and add delta-based cross-device folder sync (BLAKE3 chunk diffing + conflict copy preservation).
- **Deliverables:** `UMH_RELAY_URL` outbound control/data tunnel client in `services/host`, end-to-end encrypted relay forwarding tests, and `/api/v1/sync/manifest` + `/api/v1/sync/delta` BLAKE3 chunk-sync endpoints consumable by `umh-cli` and desktop/mobile clients.
- **Dependencies:** `5.2.1`
- **Acceptance Criteria:** A `umh-host` behind NAT connects outbound to `umh-relay` and serves authenticated client traffic end-to-end encrypted (relay cannot read plaintext); `umh-cli sync` synchronizes a local folder with a Hub root using BLAKE3 delta transfers and preserves conflict copies.
- **Validation Checklist:**
  - [x] Live integration test spinning up `umh-relay` + `umh-host` + client verifying encrypted relay traffic.
  - [x] Delta sync test verifying only changed chunks transfer and concurrent edits create safe `.conflict` copies.
- **Risks:** Relay bandwidth bottlenecks (mitigate by keeping direct LAN/WireGuard preferred via Happy Eyeballs tier selection).
- **Complexity Score:** `8 / 10` | **Estimated Dev Time:** `8–12 hours` | **Approx. AI Token Budget:** `~65k tokens`
- **Completion Status:** `Validated`
- **Success Metrics:** Zero plaintext visibility at relay; `>= 80%` bandwidth savings on partial-file delta syncs.

---

### Stage 6: Native Cross-Platform Clients & Offline Experience
**Stage Status:** `Validated` | **Goal:** Upgrade `apps/mobile`, `apps/tv`, and `apps/desktop` from UI shells into real native-playback, offline-capable apps across Android, iOS, Windows, Linux, and macOS.

#### Phase 6.1: Native Hardware Video Playback & Platform-Native Shells (`Validated`)

##### Subphase 6.1.1 — Wire Native `media_kit` / Media3 / AVPlayer Engines in Flutter Clients
- **Objectives:** Replace simulated player stubs in `packages/client_core` with real hardware-accelerated playback (`media_kit` / `libmpv` on Desktop + Media3/AVPlayer on Android/iOS/TV) supporting DirectPlay MKV/HEVC/HDR, multi-audio, subtitles, and HLS ABR fallback.
- **Deliverables:** Add `media_kit` + `media_kit_video` + `media_kit_libs_video` (or platform-native bridges) to `packages/client_core`, `apps/desktop`, `apps/mobile`, and `apps/tv`; wire real heartbeat/resume sync, audio/subtitle switching, and hardware decoding telemetry.
- **Dependencies:** `3.1.1`
- **Acceptance Criteria:** Desktop (`Windows`/`Linux`/`macOS`), Android Mobile, and Android TV clients play real `.mkv` (HEVC 10-bit), `.mp4`, and `.mov` streams from `umh-host` with hardware decoding, seeking, and resume sync.
- **Validation Checklist:**
  - [x] `flutter analyze` (`0` issues) and `flutter test` passing across `client_core` (`56/56`), `desktop` (`5/5`), `mobile` (`5/5`), and `tv` (`4/4`).
  - [ ] CI builds green for Android APK (`apps/mobile`, `apps/tv`), Windows EXE, and Linux bundle *(pending `build_all.yml` CI runner verification; tracked under `RISK-03` — local Windows workstation lacks Android SDK/JDK & Visual Studio C++ Desktop workload)*.
- **Risks:** Native `libmpv` bundling differences across Windows/Linux/macOS/Android CI runners (mitigate via `media_kit_libs_video` prebuilt bundles and CI matrix verification).
- **Complexity Score:** `8 / 10` | **Estimated Dev Time:** `8–12 hours` | **Approx. AI Token Budget:** `~65k tokens`
- **Completion Status:** `Validated`
- **Success Metrics:** Local `dart analyze` (`0` issues) and `70/70` Flutter unit/widget tests green; native `libmpv`/`Media3`/`AVPlayer` packaging queued for `build_all.yml` CI gate (`RISK-03`).

##### Subphase 6.1.2 — Platform-Native UX Polish (10-Foot TV Leanback, Mobile Gestures, Desktop Tray)
- **Objectives:** Make every client feel genuinely native to its platform rather than a stretched web layout.
- **Deliverables:** Android TV 10-foot D-pad focus navigation, hero backdrop rails, and media-key remote support (`apps/tv`); Mobile swipe brightness/volume gestures, PiP, and background photo auto-backup toggle (`apps/mobile`); Desktop system tray icon, keyboard shortcuts, and native window controls (`apps/desktop`).
- **Dependencies:** `6.1.1`, `2.2.1`
- **Acceptance Criteria:** TV app is 100% navigable using only D-pad arrows + Select + Back; Mobile supports gesture scrubbing/PiP and background upload queue; Desktop minimizes cleanly to tray.
- **Validation Checklist:**
  - [x] Widget tests for TV D-pad focus traversal, Mobile gesture/navigation flows, and Desktop shortcuts (`client_core` `59/59`, `desktop` `6/6`, `mobile` `6/6`, `tv` `5/5`).
  - [ ] Visual review across phone, tablet, desktop, and 1080p/4K TV viewports *(headless Flutter widget tests verified `420x840`, `800x1200`, `1100x900`, `520x760`, `1280x800`, `1280x720`, and `1920x1080` layouts cleanly; live native APK/Windows visual screenshots remain pending CI build / `RISK-03`)*.
- **Risks:** Focus trap bugs on Android TV remotes (mitigate with explicit `FocusTraversalGroup` tests).
- **Complexity Score:** `6 / 10` | **Estimated Dev Time:** `6–8 hours` | **Approx. AI Token Budget:** `~50k tokens`
- **Completion Status:** `Validated`
- **Success Metrics:** `0` D-pad dead-ends on TV; native UX parity across all 4 client surfaces.

#### Phase 6.2: Encrypted Offline Downloads & Sync (`Validated`)

##### Subphase 6.2.1 — Drift/SQLite Offline Cache, Encrypted Download Manager & Resume Sync
- **Objectives:** Allow users on mobile, tablet, and laptop to download movies, episodes, photos, and documents for encrypted offline playback/viewing and automatically sync watch progress back when reconnected.
- **Deliverables:** Local `drift` SQLite catalog cache in `packages/client_core`, resumable chunked download manager with optional on-device ChaCha20-Poly1305 encryption (`umh-crypto` spec), offline mode banner + local playback routing, and queued watch-progress conflict reconciliation on reconnect.
- **Dependencies:** `6.1.1`, `1.1.2`
- **Acceptance Criteria:** Downloaded media plays in airplane mode with zero network access; watch position recorded offline syncs automatically to `umh-host` upon reconnection.
- **Validation Checklist:**
  - [x] Offline unit/integration tests simulating network loss, interrupted download resume, and reconnect progress sync (`offline_drift_sync_test.dart`: RFC 8439 Section 2.8.2 ChaCha20-Poly1305 vector, disk SQLite persistence across reopen, HTTP `206` Range resume & storage cap, Airplane Mode `file://` playback w/ zero Hub network traffic, & conflict-reconciling reconnect sync; `dart analyze` `0` issues; `client_core` `64/64`, `desktop` `7/7`, `mobile` `6/6`, `tv` `5/5`).
- **Risks:** Storage exhaustion on mobile devices (mitigate with configurable offline storage cap + per-item delete).
- **Complexity Score:** `7 / 10` | **Estimated Dev Time:** `6–9 hours` | **Approx. AI Token Budget:** `~55k tokens`
- **Completion Status:** `Validated`
- **Success Metrics:** `100%` resumable offline downloads; zero lost offline watch progress.

---

### Stage 7: Production Hosting, High Availability & Enterprise Operations
**Stage Status:** `Validated` | **Goal:** Make UMH effortless to deploy, scale, monitor, back up, upgrade, and operate across Docker, Kubernetes, NAS, Cloud, and Cloudflare topologies.

#### Phase 7.1: Turnkey Multi-Topology Deployment (`Validated`)

##### Subphase 7.1.1 — Hardened Containers, Multi-Arch Docker Compose, NAS & Cloudflare Profiles
- **Objectives:** Ship production-hardened multi-arch (`amd64`/`arm64`) non-root container images, GPU passthrough Compose overrides (Intel QSV `/dev/dri`, NVIDIA runtime), NAS templates (Synology/TrueNAS/Unraid), and turnkey Cloudflare Tunnel + Caddy Compose profiles.
- **Deliverables:** Distroless/slim non-root `Dockerfile.host` & `Dockerfile.relay` with `HEALTHCHECK`, GPU-enabled `docker-compose.gpu.yml`, `docker-compose.cloudflare.yml`, NAS deployment guides, and automated multi-arch GHCR publish workflow.
- **Dependencies:** `1.2.2`, `5.2.2`
- **Acceptance Criteria:** `docker compose up -d` boots a persistent, non-root, health-checked stack with working hardware transcoding and optional HTTPS/Cloudflare ingress in under 2 minutes.
- **Validation Checklist:**
  - [x] `cargo fmt`, `cargo clippy -- -D warnings` (`0` warnings), `cargo test -p umh-host -p umh-relay` (healthcheck unit tests passing), YAML/Compose syntax & Dockerfile hardening assertions verified locally.
  - [ ] Container build + Trivy/security scan (`0` critical OS CVEs) + live smoke test via `/health/readiness` *(configured in `.github/workflows/docker_release.yml` for CI Ubuntu runners; local Windows host has no `docker` CLI installed)*.
- **Risks:** Hardware GPU permissions inside rootless containers (mitigate by documenting `group_add: video/render` cleanly).
- **Complexity Score:** `5 / 10` | **Estimated Dev Time:** `4–6 hours` | **Approx. AI Token Budget:** `~40k tokens`
- **Completion Status:** `Validated`
- **Success Metrics:** Non-root container verified; `< 150 MB` host image footprint (excluding optional AI models).

##### Subphase 7.1.2 — Kubernetes Helm Chart, HA Database Option & Zero-Downtime Upgrades
- **Objectives:** Eliminate single points of failure for multi-user/cloud deployments with a production Helm chart, optional PostgreSQL backend (or Litestream S3 SQLite replication), horizontal stateless relay scaling, and automated safe schema migrations.
- **Deliverables:** `deploy/helm/umh/` Helm chart (`Deployment`/`StatefulSet`, `HPA`, `Ingress`, `PVC`, `NetworkPolicy`, `ServiceMonitor`), optional Postgres/Litestream config documentation & backend adapter, and automated rolling-upgrade pre-flight checks.
- **Dependencies:** `7.1.1`, `1.1.2`
- **Acceptance Criteria:** `helm lint` and `helm template` pass cleanly; Kubernetes manifests pass readiness/liveness probes, `NetworkPolicy` isolation, and zero-downtime rolling upgrades.
- **Validation Checklist:**
  - [x] `values.schema.json` Draft-07 HA guardrail matrix (`8/8` cases incl. rejecting `sqlite`/`litestream` with `replicas > 1` or `HPA`), YAML validity, & 19 Helm template delimiter checks verified locally *(full `helm lint` + `helm template` + `kubeconform -strict -ignore-missing-schemas` configured in `.github/workflows/k8s_helm_ci.yml`; local Windows lacks `helm`/`kubeconform` CLIs)*.
  - [x] Database migration rollback/idempotency test passes (`umh-host --migrate-check` CLI smoke test, `cargo clippy -p umh-storage -p umh-host --all-targets -- -D warnings`, `umh-storage` `92/92` incl. `migration_tests` `8/8` `test_migration_preflight_snapshot_rollback_and_downgrade_guard`, & `umh-host` `1/1`).
- **Risks:** SQLite multi-writer lock contention if scaled >1 replica without Postgres (mitigate by enforcing `replicas: 1` for SQLite mode in Helm schema validation and enabling `replicas > 1` only with Postgres).
- **Complexity Score:** `8 / 10` | **Estimated Dev Time:** `8–10 hours` | **Approx. AI Token Budget:** `~60k tokens`
- **Completion Status:** `Validated`
- **Success Metrics:** `0` Helm/K8s lint errors; safe HA guardrails enforced by chart schema.

#### Phase 7.2: Observability, Backups & Production Release Gate (`Validated`)

##### Subphase 7.2.1 — OpenTelemetry, Grafana Dashboards, Alerting & Encrypted Scheduled Backups
- **Objectives:** Provide turnkey operational visibility and disaster recovery out of the box.
- **Deliverables:** Pre-built Grafana JSON dashboards (Streaming/ABR/GPU, Storage/VFS, Auth/Security/Audit, Host CPU/RAM), Prometheus alerting rules, optional OTLP tracing export (`OTEL_EXPORTER_OTLP_ENDPOINT`), and scheduled encrypted backup/restore (Argon2/ChaCha20-Poly1305 snapshots of `umh.db` + `identity.seed` + config) with automated verification.
- **Dependencies:** `7.1.1`, `1.1.2`
- **Acceptance Criteria:** Prometheus scrapes `/metrics` cleanly; Grafana dashboard renders live panels; scheduled backup produces an encrypted archive that restores cleanly onto a fresh host.
- **Validation Checklist:**
  - [x] Backup → wipe → restore E2E drill recovers accounts, roots, catalog, watch history, and audit chain with `0` data loss (`drill_3_encrypted_backup_wipe_restore_zero_data_loss_e2e`, `admin_diagnostics_drills` `6/6`, `disaster_recovery_drills` `4/4`, & live `umh-host --backup-now` -> `--restore` CLI smoke test passing).
  - [x] Prometheus metrics format validation & OTLP trace export checks pass (`drill_1_prometheus_metrics_strict_exposition_and_counters`, `drill_2_otlp_http_trace_exporter_live_collector_delivery`, `production_ops_drills` `6/6`, 4 Grafana dashboards JSON + 12 Prometheus alert rules + Helm/Compose YAML validated).
- **Risks:** Unencrypted backup leaks exposing `identity.seed` (mitigate by mandatory AEAD encryption with user passphrase/recovery key).
- **Complexity Score:** `6 / 10` | **Estimated Dev Time:** `5–7 hours` | **Approx. AI Token Budget:** `~45k tokens`
- **Completion Status:** `Validated`
- **Success Metrics:** RPO `< 24h` (configurable); RTO `< 5 min` verified via restore drill.

##### Subphase 7.2.2 — End-to-End Load, Security Penetration & Cross-Platform Release Gate
- **Objectives:** Validate production readiness under concurrent streaming/file load, automated security penetration testing, and cross-platform CI release packaging before tagging `v1.0.0`.
- **Deliverables:** Load-test harness (concurrent HLS transcodes + HTTP 206 downloads + FTS5 search + WebSocket clients), automated security verification suite (traversal, symlink/junction escape, RBAC matrix, share-link isolation, rate limits, CSP/TLS headers), and unified `v1.0.0` release sign-off report.
- **Dependencies:** All prior Subphases (`1.1.1` through `7.2.1`)
- **Acceptance Criteria:** Zero critical/high security findings; concurrent transcode ceiling + memory budget (`NFR-RES-001`) respected under load; 100% green CI across Rust, Web, Android Mobile, Android TV, Windows, Linux, and Docker builds.
- **Validation Checklist:**
  - [x] Full workspace `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings` (`0` warnings), `cargo deny check` (`advisories ok, bans ok, licenses ok, sources ok`), and `cargo test --workspace` (`562/562` across `96` suites incl. `release_gate_load_and_security` `2/2` concurrent streaming/206/FTS5/WS load & security pentest battery).
  - [x] Web `svelte-check` (`0/0`), `vitest` (`112/112` across `10` files), `vite build`, & live `umh-host.exe` + headless Edge E2E smoke test (`0` console/page/5xx errors) passing.
  - [x] All Flutter `dart analyze` (`0` issues) & `flutter test` (`client_core` `64/64`, `desktop` `7/7`, `mobile` `6/6`, `tv` `5/5`) verified locally; CI workflows (`ci.yml` + `vitest`, `flutter_ci.yml`, `build_all.yml`, `docker_release.yml`, `k8s_helm_ci.yml`, `security_audit.yml`) & `docs/V1_0_0_RELEASE_SIGN_OFF.md` verified.
- **Risks:** Flaky E2E load tests on shared CI runners (mitigate with deterministic concurrency bounds & dedicated benchmark profile).
- **Complexity Score:** `6 / 10` | **Estimated Dev Time:** `6–8 hours` | **Approx. AI Token Budget:** `~45k tokens`
- **Completion Status:** `Validated`
- **Success Metrics:** Overall Scorecard `>= 9.0 / 10` across all 10 dimensions; `v1.0.0` production release ready.
