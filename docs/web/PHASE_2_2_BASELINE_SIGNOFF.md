# Universal Media Hub — Phase 2.2 Baseline Sign-Off & Lock

**Document ID:** `UMH-WEB-BASELINE-V1.0`  
**Phase:** Phase 2.2 — SvelteKit Web & Administration Portal  
**Status:** `LOCKED` & `COMPLETED`  
**Date:** 2026-11-29  
**Governing ADRs:** `ADR-001`, `ADR-003`, `ADR-006`, `ADR-008`, `ADR-011`, `ADR-012`, `ADR-013`  
**Author / Sign-Off:** SvelteKit / Web Lead, Systems Lead, Security Lead, Principal Architect  

---

## 1. Executive Summary

Phase 2.2 delivers the complete, self-hosted, production-ready Web Application and Administration Portal for Universal Media Hub (UMH). Built on SvelteKit 2, Svelte 5 runes (`$state`, `$derived`, `$effect`), TypeScript, and Tailwind CSS, the application delivers a futuristic dark design system with comprehensive WCAG 2.2 AA accessibility.

In strict compliance with `ADR-003`, the production web application compiles to a static single-page application (SPA) via `@sveltejs/adapter-static` and is embedded directly into the Rust Axum host daemon binary at compile time via `rust-embed`. This delivers a **zero-Node.js operational runtime**, enabling the entire Universal Media Hub host daemon (backend APIs, WebSockets, background indexing, transcode supervisor, and responsive web portal) to be distributed as a single lightweight binary on Windows, Linux, and macOS.

All 10 subphases (`2.2.1` through `2.2.10`) have been executed, integrated, tested, and validated with zero mocks, zero placeholders, and zero simulated production data.

---

## 2. Comprehensive Subphase Audit

| Subphase | Deliverable / Component | Status | Verification Evidence |
| :--- | :--- | :--- | :--- |
| **`2.2.1`** | **SvelteKit 2 SPA Scaffolding & Axum Asset Integration**<br>Project scaffolding in `apps/web`, Tailwind CSS custom dark design system, atomic UI primitives (`Button`, `Card`, `Badge`, `Input`, `Header`), and compile-time Axum asset embedding via `rust-embed` with precompressed asset fallback. | `COMPLETED` | `apps/web/build/` static SPA generated; 5 integration tests passing in `crates/umh-api/tests/web_assets_tests.rs`. |
| **`2.2.2`** | **Web API Client Layer, WebSocket Store & Auth State**<br>Typed `ApiClient` with bearer token injection and 401 refresh queue; full-duplex WebSocket client (`wsClient`) with reconnect backoff and wildcard `storage:*` subscriptions; Svelte 5 runes reactive `authStore`; accessible auth components (`LoginForm`, `BootstrapWizard`, `ProfileSwitcher`, `PinModal`). | `COMPLETED` | 8 Vitest unit tests passing in `apps/web/tests/auth_client.test.ts`. |
| **`2.2.3`** | **Application Shell, Sidebar & Global Command Palette**<br>Master application shell (`Shell.svelte`), responsive sidebar (`Sidebar.svelte`) with collapsible desktop view and mobile navigation bar, global command palette (`Ctrl+K`/`Cmd+K`) with keyword filtering and RBAC admin action gating, and WCAG-compliant toast notification system (`toast.svelte.ts`, `Toast.svelte`). | `COMPLETED` | 8 Vitest unit tests passing in `apps/web/tests/shell.test.ts`. |
| **`2.2.4`** | **Storage Studio Web Manager**<br>Comprehensive storage management view (`StorageStudio.svelte`), system-wide capacity gauges (`StorageTelemetryGauges.svelte`), 7-state lifecycle indicator badges (`StorageStatusBadge.svelte`), accessible root enrollment modal (`EnrollRootModal.svelte`) with client-side forbidden OS path warnings per `NFR-SEC-001`, root editing modal (`EditRootModal.svelte`), and real-time health probing with round-trip latency reporting. | `COMPLETED` | 10 Vitest unit tests passing in `apps/web/tests/storage_studio.test.ts`. |
| **`2.2.5`** | **Universal Remote Files Web Explorer**<br>Directory browser (`FileExplorer.svelte`) with dual table/grid layouts, breadcrumb path traversal, directory-first column sorting, 4 MB chunked resumable upload engine staging into `.umh-staging` with drag-and-drop dropzone (`UploadDropzone.svelte`), file metadata inspection with copyable BLAKE3 hash (`FileMetadataModal.svelte`), and historical version restore from `.umh-versions` (`FileVersionsModal.svelte`). | `COMPLETED` | 10 Vitest unit tests passing in `apps/web/tests/files_explorer.test.ts`. |
| **`2.2.6`** | **Media Library Web View**<br>Catalog browsing interface (`MediaDashboard.svelte`), spotlight hero banner with high-res backdrop, Continue Watching horizontal carousel with resume progress bars (`FR-MED-007`), Next Up episodic strip (`FR-MED-008`), domain tabs (Movies, TV Shows, Music, Photos), poster card with 4K HDR resolution pill and community rating (`PosterCard.svelte`), and 2-phase scanner modal with real-time discovery telemetry and poison-file quarantine inspector (`MediaScannerModal.svelte`). | `COMPLETED` | 10 Vitest unit tests passing in `apps/web/tests/media_library.test.ts`. |
| **`2.2.7`** | **Web Video Player & Adaptive HLS Streaming**<br>Accessible full-screen media player (`VideoPlayer.svelte`), `hls.js` MSE ABR playback, native HLS fallback, Direct Play / Remux progressive stream fallback, dynamic quality ladder selector (Auto, 1080p, 720p, etc.), playback speed selector, WebVTT subtitle track overlays, audio stream switcher, volume/mute controls, time scrubber, keyboard shortcuts, and 10s playback progress heartbeats (`FR-STM-003`). | `COMPLETED` | 8 Vitest unit tests passing in `apps/web/tests/video_player.test.ts`. |
| **`2.2.8`** | **Administration Console Web Dashboard**<br>Unified administrative management console (`AdminConsole.svelte`), host system telemetry cards (CPU utilization, memory RSS, active sessions, storage capacity, accounts), Live Transcode Supervisor with dynamic concurrency limits slider (1..4 clamped per `NFR-RES-001`), 4K CPU prohibition guardrail pill (`NFR-RES-003`), active transcode process table with emergency kill switches, and cryptographic BLAKE3 audit log inspector with one-click mathematical hash-chain verification and signed JSON export (`FR-IAM-010`). | `COMPLETED` | 9 Vitest unit tests passing in `apps/web/tests/admin_console.test.ts`. |
| **`2.2.9`** | **Device Pairing, QR Code & Enrolled Devices UI**<br>Zero-trust device pairing modal (`PairingModal.svelte`), stylized SVG QR code matrix rendering `umh://pair?...`, 8-character `XXXX-XXXX` copyable short-code display, visual device fingerprint pill (`UMH-DEV-XXXX-XXXX-XXXX`), 5-minute animated circular countdown timer, short-code input with auto-formatting, role assignment selector, and enrolled devices manager with instant session revocation buttons (`FR-IAM-005`, `ADR-011`). | `COMPLETED` | 10 Vitest unit tests passing in `apps/web/tests/pairing_ui.test.ts`. |
| **`2.2.10`** | **Phase 2.2 Baseline Lock & Phase Sign-Off**<br>Execution of full automated test suites, static SPA production compilation, `svelte-check` type checking, comprehensive phase audit, and formalization of baseline sign-off report. | `COMPLETED` | All 73 Vitest tests passing; 0 errors/0 warnings in `svelte-check`; static production build compiled; formal baseline sign-off document locked. |

---

## 3. Architectural & Engineering Invariants Verification

1. **Zero-Node.js Production Runtime (`ADR-003`):**
   - The entire web application compiles to static HTML/JS/CSS assets via `@sveltejs/adapter-static` in `apps/web/build/`.
   - Axum embeds these static assets at compile time using `rust-embed` with precompressed Brotli/Gzip handling and SPA client-side routing fallback.
   - Host nodes run zero Node.js processes, zero npm dependencies, and zero external CDNs in production.

2. **Fine-Grained Svelte 5 Runes Reactivity:**
   - All state stores (`auth`, `storage`, `files`, `mediaStore`, `playerStore`, `adminStore`, `pairingStore`, `toast`) utilize Svelte 5 runes (`$state`, `$derived`, `$effect`).
   - Derived computations (e.g. storage utilization percentages, filtered search results, quality ladders, transcode counts) are computed with zero manual subscription overhead or memory leaks.

3. **Zero-Trust Host Containment & Denylist Enforcement (`NFR-SEC-001`, `ADR-008`):**
   - The web enrollment dialog validates storage paths client-side against OS forbidden system directories (`C:\Windows`, `/etc`, etc.) with warnings, in addition to kernel-level checks on the host.

4. **Deterministic 4-Stage Streaming Cascade & Resource Protection (`ADR-006`, `NFR-RES-001`, `NFR-RES-003`):**
   - Direct Play and Direct Stream container remux are prioritized over full transcode.
   - 4K CPU video transcoding is strictly prohibited in the supervisor to safeguard host CPU headroom.
   - Dynamic concurrency limits are clamped between 1 and 4.
   - Playback progress is synchronized every 10 seconds via heartbeats updating watch bookmarks.

5. **Tamper-Evident BLAKE3 Cryptographic Audit Integrity (`FR-IAM-010`, `ADR-012`):**
   - The Admin Console provides one-click browser verification of the append-only BLAKE3 hash chain ($H_n = \text{BLAKE3}(H_{n-1} \mathbin{\Vert} \text{CBOR}_n)$), evaluating all records mathematically with instant visual tamper alerts.

6. **WCAG 2.2 AA Accessibility & Responsive Navigation (`NFR-ACC-001`):**
   - All interactive controls feature visible focus rings (`:focus-visible`), ARIA dialog roles, polite screen-reader announcements for toasts, and full keyboard navigation (Space, Enter, Escape, Arrow keys, `Ctrl+K`).

---

## 4. Test Verification Evidence

```text
 RUN  v4.1.12 apps/web

 ✓ tests/auth_client.test.ts     (8 tests)  18ms
 ✓ tests/admin_console.test.ts   (9 tests)  9ms
 ✓ tests/video_player.test.ts    (8 tests)  11ms
 ✓ tests/media_library.test.ts   (10 tests) 12ms
 ✓ tests/storage_studio.test.ts  (10 tests) 23ms
 ✓ tests/shell.test.ts           (8 tests)  27ms
 ✓ tests/pairing_ui.test.ts      (10 tests) 29ms
 ✓ tests/files_explorer.test.ts  (10 tests) 35ms

 Test Files  8 passed (8)
      Tests  73 passed (73)
   Duration  1.73s
```

```text
> svelte-kit sync && svelte-check --tsconfig ./tsconfig.json
svelte-check found 0 errors and 0 warnings
```

```text
> vite build
✓ built in 1.92s
> Using @sveltejs/adapter-static
  Wrote site to "build"
  ✔ done
```

---

## 5. Phase 2.2 Exit Criteria Checklist

- [x] **Criterion 1:** SvelteKit 2 SPA project scaffolded, Tailwind CSS dark design system integrated, and compile-time Axum asset embedding verified.
- [x] **Criterion 2:** Typed API client layer, WebSocket reconnect client, Svelte 5 auth store, and bootstrap/login/PIN modals verified.
- [x] **Criterion 3:** Responsive application shell, collapsible sidebar, global command palette (`Ctrl+K`), and WCAG-compliant toast notification store operational.
- [x] **Criterion 4:** Storage Studio web manager with disk capacity gauges, 7-state lifecycle badges, root enrollment with path containment warnings, and live health probes verified.
- [x] **Criterion 5:** Universal Remote Files explorer with breadcrumb navigation, dual grid/table views, 4 MB chunked resumable upload staging into `.umh-staging`, and `.umh-versions` restore verified.
- [x] **Criterion 6:** Media Library web view with spotlight hero banner, Continue Watching carousel, Next Up strip, domain tabs, poster cards with 4K HDR pills, and 2-phase scanner modal with poison-file quarantine log operational.
- [x] **Criterion 7:** Web Video Player with `hls.js` MSE ABR streaming, native HLS fallback, Direct Play, quality ladder switcher, WebVTT subtitles, and 10s watch progress heartbeats verified.
- [x] **Criterion 8:** Administration Console with host telemetry cards, Live Transcode Supervisor with concurrency slider and emergency kill switches, and BLAKE3 audit log inspector with mathematical hash-chain verification and signed export verified.
- [x] **Criterion 9:** Device Pairing modal with stylized SVG QR code, 8-character `XXXX-XXXX` short-code display, 5-minute circular countdown timer, short-code verification input, and enrolled devices list with instant revocation verified.
- [x] **Criterion 10:** All 73 Vitest frontend unit tests passing, `svelte-check` passing with 0 errors and 0 warnings, static production SPA bundle generated, and formal baseline sign-off locked.

---

## 6. Baseline Lock Declaration

**Phase 2.2 (SvelteKit Web & Administration Portal) is hereby declared 100% COMPLETED and formally LOCKED under baseline `UMH-WEB-BASELINE-V1.0`.**

No further modifications to Phase 2.2 deliverables are permitted without an approved architectural change request. Progression to **Phase 2.3 (Universal Flutter Client Suite — Mobile, Desktop & TV)** is queued and awaiting explicit user authorization at the mandatory phase completion gate.
