# Universal Media Hub — Staged Development Governance & Roadmap

**Governance Protocol:** Stage → Phase → Subphase · Sequential single-subphase execution · Explicit approval gate after every subphase  
**Status Legend:** `✅ Completed` | `🟡 In Progress` | `⚪ Not Started` | `🔴 Blocked`

---

## Overall Progress Tracker

| Stage | Phase | Subphase | Title | Status | Max Time Budget | Actual Effort |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| **Stage 1: Media Playback & ABR** | **1.1: Timeline, Seeking & ABR Ladder** | **1.1.1** | Playback Timeline Stability, Player Overlay Contrast & Continue Watching Resolution | ✅ Completed | 20 min | 14 min |
| **Stage 1: Media Playback & ABR** | **1.1: Timeline, Seeking & ABR Ladder** | **1.1.2** | Expanded Bitrate Ladder (360p/240p) & Network/Buffer Graceful ABR Downgrade | ✅ Completed | 25 min | 16 min |
| **Stage 1: Media Playback & ABR** | **1.1: Timeline, Seeking & ABR Ladder** | **1.1.3** | Hardware Encoder Probing & AI/GPU Upscaling Technical Evaluation | ✅ Completed | 20 min | 16 min |
| **Stage 2: Theme Architecture Refactor** | **2.1: Semantic Design Tokens** | **2.1.1** | Tailwind Semantic Token System (`tailwind.config.js` + CSS Tokens) & Native Presets | ✅ Completed | 25 min | 14 min |
| **Stage 2: Theme Architecture Refactor** | **2.1: Semantic Design Tokens** | **2.1.2** | Component-Wide Token Migration (Storage Studio, Files, Modals, Tables & Controls) | ✅ Completed | 25 min | 22 min |
| **Stage 3: Responsive Multi-Device UI** | **3.1: Viewport, DPI & 10-Foot Adaptation** | **3.1.1** | Web Responsive Grids, Mobile Navigation, High-DPI & 200% Zoom Adaptation | ✅ Completed | 25 min | 20 min |
| **Stage 3: Responsive Multi-Device UI** | **3.1: Viewport, DPI & 10-Foot Adaptation** | **3.1.2** | Cross-Platform Breakpoints & Focus Parity (Desktop / Mobile / TV Flutter Clients) | ✅ Completed | 20 min | 14 min |
| **Stage 4: High-Value Functional Enhancements** | **4.1: Discovery, Library & Productivity** | **4.1.1** | Embedded MKV Subtitle/Audio Track Switching, Mark Played/Unplayed & Photo Previews | ✅ Completed | 25 min | 21 min |
| **Stage 4: High-Value Functional Enhancements** | **4.1: Discovery, Library & Productivity** | **4.1.2** | Real OS Disk Capacity Telemetry (`statvfs`/Win32), Incremental Auto-Rescan & Batch Transfers | ✅ Completed | 20 min | 16 min |
| **Stage 5: TV & Casting Ecosystem** | **5.1: Discovery, Remote Control & Sync** | **5.1.1** | LAN Device Discovery Service (mDNS / SSDP / DLNA / Cast Targets) & UI Picker | ✅ Completed | 25 min | 16 min |
| **Stage 5: TV & Casting Ecosystem** | **5.1: Discovery, Remote Control & Sync** | **5.1.2** | Remote Playback Handover, WebSocket Media Session Control & Cross-Device Sync | ✅ Completed | 25 min | 18 min |

**Overall Roadmap Completion:** `11 / 11` Subphases Completed (`100.0%`) — **All Roadmap Stages 1–5 Complete!**

---

## Subphase Logs & Course-Correction Records

### Stage 1 → Phase 1.1 → Subphase 1.1.1: Playback Timeline Stability, Player Overlay Contrast & Continue Watching Resolution
- **Status:** ✅ Completed (Time Budget: `20 min` | Actual: `14 min`)
- **Design:**
  - Lock `playerStore.duration` to server-probed `session.duration_secs` instead of overwriting with partial growing `-hls_playlist_type event` `videoElement.duration`.
  - Track `bufferedSecs` (`videoElement.seekable`) for visual scrubber frontier rendering and clamp out-of-range forward seeks cleanly to the furthest encoded edge instead of stalling `hls.js`.
  - Throttle `hls.js` fatal `NETWORK_ERROR` / `MEDIA_ERROR` recovery (1500ms cooldown) to prevent tight retry storms.
  - Scope dark cinema theater contrast rules onto `#umh-player-root` (`(1, 1, 1)` specificity) so header title, close button, and scrubber timestamps remain crisp white even when the application theme is Daylight Light or Warm Paper.
  - Resolve `Continue Watching` items against indexed `mediaStore.movies` and `mediaStore.series` episodes in `MediaDashboard.svelte` so human-friendly titles (`Ben 10 — Episode 6`, `Season 4 • Episode 6`) and valid `versionId` values are rendered and passed on click.
- **Course-Correction Check:**
  - Confirmed zero scope drift into Subphase 1.1.2 (360p/240p ladder) or Stage 2 (Tailwind token refactor) beyond strictly fixing the broken `#umh-player-root` overlay readability spotted in the uploaded screenshots.

### Stage 1 → Phase 1.1 → Subphase 1.1.2: Expanded Bitrate Ladder (360p/240p) & Network/Buffer Graceful ABR Downgrade
- **Status:** ✅ Completed (Time Budget: `25 min` | Actual: `16 min`)
- **Design & Implementation:**
  - `crates/umh-api/src/routes/streaming.rs` (`build_abr_tiers`): Expanded live FFmpeg ABR generation from a 3-tier ladder (`1080p`/`720p`/`480p`) to a source-resolution-capped 5-tier ladder adding `360p` (`640x360`, `500k` video + `64k` audio) and `240p` (`426x240`, `250k` video + `48k` audio). Kept `crates/umh-streaming/src/abr.rs` contract intact for existing `umh-streaming` unit tests (`tier_count() == 3` at 720p).
  - `apps/web/src/lib/stores/player.svelte.ts`: Added reactive ABR telemetry fields (`activeQualityLabel`, `networkEstimateKbps`, `bufferAheadSecs`, `abrDowngradeCount`), reset hooks, and `estimateInitialNetworkBps()` reading `navigator.connection` (`saveData`, `effectiveType` `slow-2g`/`2g`/`3g`/`4g`, `rtt`, `downlink`).
  - `apps/web/src/lib/components/player/VideoPlayer.svelte`: Configured `hls.js` EWMA bandwidth factors/estimators, wired `LEVEL_SWITCHED`, `FRAG_LOADED` high-latency detection, live forward buffer-ahead calculation, `stepDownOrLowest()` graceful downgrade on stall/timeout/network degradation (stepping down toward `240p` instead of aborting playback), dynamic `Auto (<activeQualityLabel>)` selector button, and live `#umh-player-root` ABR HUD telemetry pill.
- **Verification:**
  - Backend: `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test -p umh-streaming -p umh-api`, `cargo build -p umh-host`, and `cargo fmt --check` all exited `0`.
  - Frontend: `npm run check` (`svelte-check` 0 errors, 0 warnings), `npm test` (8 files, 74/74 Vitest assertions passed including `estimateInitialNetworkBps()` coverage in `tests/video_player.test.ts`), and `npm run build` (`vite build`) all exited `0`.
  - Live E2E (`umh-host` + headless Edge CDP + `ffprobe`): Verified `Ben 10 — Episode 1` playback (`readyState: 4`, `1920x1080`), 5 `#EXT-X-STREAM-INF` variants in `master.m3u8` (`1920x1080`, `1280x720`, `852x480`, `640x360`, `426x240`), `ffprobe` validation on live `stream_3` (`640x360` H.264+AAC, 289,896 bytes) and `stream_4` (`426x240` H.264+AAC, 158,108 bytes), UI menu options (`Auto (ABR)` + 5 tiers), and `0` leaked transcode sessions after closing player.
- **Course-Correction Check:**
  - Caught potential `crates/umh-streaming/tests/hls_tests.rs` regression early by keeping `AbrLadder::generate` untouched while expanding runtime FFmpeg variants in `umh-api::routes::streaming::build_abr_tiers`; deferred hardware/AI upscaling evaluation strictly to Subphase 1.1.3.

### Stage 1 → Phase 1.1 → Subphase 1.1.3: Hardware Encoder Probing & AI/GPU Upscaling Technical Evaluation
- **Status:** ✅ Completed (Time Budget: `20 min` | Actual: `16 min`) — **Stage 1: Media Playback & ABR Delivered (`100%`)**
- **Design & Implementation:**
  - `docs/architecture/AI_GPU_UPSCALING_EVALUATION.md`: Authored comprehensive evaluation & host benchmark report comparing Intel Arc 130T `h264_qsv` vs `libx264` across 5-tier 10-bit HEVC transcoding and 4 upscaling approaches (server neural SR, server VPP shaders, client compositor GPU edge-adaptive sharpen, and native client shaders).
  - `crates/umh-api/src/state.rs` & `services/host/src/main.rs`: Wired `HwAccelDetector` probe into `umh-host` boot via `AppState::probe_hardware_acceleration`, dynamically tuning `max_concurrent_transcodes` (`6` for verified GPU vs `2` for CPU fallback) and populating `PlaybackRequestOptions.has_gpu_accel` automatically. Raised SuperAdmin ceiling clamp in `crates/umh-api/src/routes/admin.rs` to `8` when GPU acceleration is active.
  - `crates/umh-api/src/routes/streaming.rs`: Added `GET /api/v1/streaming/capabilities` endpoint returning verified GPU engine telemetry and upscaling policy; replaced hardcoded `"libx264"` flags with unified `select_video_encoder()` / `apply_video_encoder_args()` supporting `IntelQsv` (`h264_qsv`), `NvidiaNvenc` (`h264_nvenc`), `AmdAmf`, `AppleVideoToolbox`, `LinuxVaapi`, and `CpuFallback` (plus `UMH_PREFER_CPU_TRANSCODE=1` override).
  - `apps/web/src/lib/stores/player.svelte.ts` & `VideoPlayer.svelte`: Added `upscaleMode` (`auto` / `on` / `off`, auto-active on `<= 480p` ABR tiers), zero-copy SVG `<filter id="umh-cas-upscale">` (`<feConvolveMatrix>`) compositor sharpening over `<video>`, and an accessible `Enhance` toggle control.
- **Verification:**
  - Backend: `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test -p umh-streaming -p umh-api` (including `test_streaming_capabilities_endpoint_and_gpu_concurrency`), and `cargo build -p umh-host` all exited `0`.
  - Frontend: `npm run check` (`0` errors, `0` warnings), `npm test` (`8` test files, `75/75` passed including GPU enhancer mode tests in `tests/video_player.test.ts`), and `npm run build` all exited `0`.
  - Live E2E (`umh-host` + Edge CDP): Startup probe detected `Intel QSV` (`h264_qsv`, `max_concurrent_transcodes: 6`); live `GET /api/v1/streaming/capabilities` verified GPU telemetry; Edge played `Ben 10 — Episode 1` via `h264_qsv` and dynamically activated `url("#umh-cas-upscale")` upon switching to `360p (0.6 Mbps)` (`active_transcodes: 0` after close).
- **Course-Correction Check:**
  - Rejected server-side neural upscaling (`Real-ESRGAN`/`ffmpeg-dnn`) after benchmarking confirmed it would violate `NFR-RES-001` host memory bounds (`1.5 GB`) and defeat `240p`/`360p` bandwidth savings; kept scope cleanly inside Stage 1 without leaking into Stage 2 semantic theming.

### Stage 2 → Phase 2.1 → Subphase 2.1.1: Tailwind Semantic Token System (`tailwind.config.js` + CSS Tokens) & Native Presets
- **Status:** ✅ Completed (Time Budget: `25 min` | Actual: `14 min`)
- **Design & Implementation:**
  - `apps/web/tailwind.config.js`: Configured class/attribute-aware dark mode (`['class', '[data-color-mode="dark"]']`) and defined RGB-channel semantic design token scales (`canvas`, `surface`, `surface-elevated`, `surface-inset`, `edge`, `edge-strong`, `ink`, `ink-secondary`, `ink-muted`, `accent`, `accent-hover`, `accent-ink`, `accent-soft`, `status-*`, and synchronized `umh.*` aliases) supporting Tailwind alpha modifiers (`/85`, `/35`, `/15`).
  - `apps/web/src/app.css`: Defined unified RGB design token palettes (`--umh-*`) across 7 distinct color palettes (`light`, `warm`, `nord`, `midnight`, `oled`, `hc-light`, `hc-dark`) using `[data-resolved-theme]` and consolidated the temporary legacy utility compatibility bridge onto `[data-color-mode='light'|'dark']` (cutting CSS duplication while isolating `.umh-video-theater`).
  - `apps/web/src/lib/stores/theme.svelte.ts`: Added 3 new modern/native themes (`system-native` OS auto-sync via `matchMedia('(prefers-color-scheme: dark)')`, `nord` Nordic Frost, and `oled` OLED Cinema Black), exposed `resolvedTheme` + `isDark` runes, and synchronized `data-theme`, `data-resolved-theme`, `data-color-mode`, `.dark`, and `colorScheme` on `<html>`.
  - `apps/web/src/lib/components/{Header,Button,Badge}.svelte`: Migrated app header bar, primary/secondary/outline/ghost buttons, theme switcher (8 options), and status badges onto semantic tokens cleanly.
- **Verification:**
  - Frontend: `npm run check` (`0` errors, `0` warnings), `npm test` (`8` test files, `77/77` passed including `ThemeStore` specs in `tests/shell.test.ts`), and `npm run build` exited `0`.
  - Backend: `cargo build -p umh-host` re-packed updated `apps/web/build` cleanly (`exit 0`).
  - Live Edge CDP: Verified all 8 options in `select[aria-label="UI Theme"]`, resolved `--umh-canvas`/`--umh-ink`/`data-color-mode`/`.dark` transitions (`light`, `nord`, `oled`, `hc-light`), `21_subphase_2_1_1_nord_theme.png`, `22_subphase_2_1_1_oled_theme.png`, and `HEALTH: status=healthy`.
- **Course-Correction Check:**
  - Audited Nord Frost accent contrast visually in screenshot `21_subphase_2_1_1_nord_theme.png` and refined `--umh-accent` to `#88c0d0` with `#0f172a` `--umh-accent-ink` for crisp legibility; deferred remaining page/modal migration (`StorageStudio`, `FilesExplorer`, hero gradients) strictly to Subphase 2.1.2.

### Stage 2 → Phase 2.1 → Subphase 2.1.2: Component-Wide Token Migration (Storage Studio, Files, Modals, Tables & Controls)
- **Status:** ✅ Completed (Time Budget: `25 min` | Actual: `22 min`) — **Stage 2: Theme Architecture Refactor Delivered (`100%`)**
- **Design & Implementation:**
  - Migrated all remaining Web SPA routes, shell containers, primitives, feature dashboards, tables, and dialogs onto Tailwind semantic tokens (`bg-canvas`, `bg-surface`, `bg-surface-elevated`, `bg-surface-inset`, `border-edge`, `border-edge-strong`, `text-ink`, `text-ink-secondary`, `text-ink-muted`, `bg-accent text-accent-ink`, `text-status-*`):
    - **App & Layout:** `apps/web/src/app.html`, `routes/+layout.svelte`, `routes/+page.svelte`, `lib/components/{Shell,Sidebar,Card,Input,Toast,CommandPalette}.svelte`
    - **Auth & Pairing:** `BootstrapWizard`, `LoginForm`, `PinModal`, `ProfileSwitcher`, `PairingModal`
    - **Storage Studio:** `StorageStudio`, `StorageTelemetryGauges`, `StorageStatusBadge`, `EnrollRootModal`, `EditRootModal`, `StorageOnboardingGuide`
    - **Remote Files:** `FileExplorer` (table & grid views), `UploadDropzone`, `CreateFolderModal`, `RenameFileModal`, `FileVersionsModal`, `FileMetadataModal`
    - **Media & Administration:** `MediaDashboard` (tabs, hero spotlight, Next Up, music table, movie/series modals), `MediaScannerModal`, `PosterCard`, `AdminConsole` (system cards, transcode table, concurrency slider, audit chain table, confirmation dialogs), `PlatformHub`
  - **CSS Architecture Cleanup (`apps/web/src/app.css`):** Removed the ~121-line temporary `!important` legacy class override bridge, shrinking client CSS (`50.94 kB` / `9.02 kB` gzip) while retaining isolated dark cinema styling on `#umh-player-root` (`VideoPlayer.svelte`).
- **Verification:**
  - Codebase audit verified zero non-intentional dark-color leaks across all Svelte components (`VideoPlayer.svelte` `#umh-player-root` cinema overlay + brand gradient CTAs intentionally preserved).
  - Frontend: `npm run check` (`0` errors, `0` warnings), `npm test` (`8` test files, `77/77`), and `npm run build` all exited `0`.
  - Backend: `cargo build -p umh-host` re-packed updated static assets cleanly (`exit 0`).
  - Live Edge CDP across themes: Verified `bodyBg` + `cardBg` + `headingColor` across `#storage` (`light`: `rgb(248, 250, 252)` / `rgb(255, 255, 255)`), `#files` (`warm`: `rgb(246, 242, 232)` / `rgb(255, 253, 248)`), and `#admin` (`nord`: `rgb(46, 52, 64)` / `rgb(59, 66, 82)`), captured in `23_subphase_2_1_2_storage_light.png`, `24_subphase_2_1_2_files_warm.png`, and `25_subphase_2_1_2_admin_nord.png`.
- **Course-Correction Check:**
  - E2E validation initially flagged `app.html` (`class="dark"` and `bg-[#090d16]`) leaving `bodyBg` at dark slate under light themes; fixed `app.html` immediately and re-verified all builds and live theme metrics cleanly without spilling into Stage 3 responsive layout refactors.

### Stage 3 → Phase 3.1 → Subphase 3.1.1: Web Responsive Grids, Mobile Navigation, High-DPI & 200% Zoom Adaptation
- **Status:** ✅ Completed (Time Budget: `25 min` | Actual: `20 min`)
- **Design & Implementation:**
  - `apps/web/src/lib/components/Header.svelte`: Resolved header wrapping/crowding across tablet and zoomed widths by scoping redundant top navigation items to `xl:flex` (leaving `Sidebar.svelte` rail active on `md–lg`), adding `whitespace-nowrap shrink-0` across brand/nav/CTA pills, compacting mobile `<sm` spacing, and adding a header search icon trigger (`onOpenCommandPalette`) for `<md` viewports.
  - `apps/web/src/lib/components/Shell.svelte` & `Sidebar.svelte`: Added `min-w-0` + `overflow-x-hidden` on workspace flex columns to prevent wide child content from forcing horizontal scroll; wired safe-area bottom clearance (`pb-[calc(4.25rem+env(safe-area-inset-bottom))] md:pb-0`) and refined the mobile bottom navigation bar (`min-h-[44px]` touch targets, `min-w-0 truncate` labels, safe-area inset bottom padding).
  - `apps/web/src/routes/+page.svelte` & `app.css`: Applied fluid `clamp()` hero typography (`clamp(1.15rem,2.1vw,1.55rem)`), widened workspace max-width (`max-w-[1600px]`), made mobile Quick Jump pills single-line scrollable (`whitespace-nowrap shrink-0`), added `touch-action: manipulation`, font smoothing, and `@media (prefers-reduced-motion: reduce)` handling, and switched dialogs to `max-h-[90dvh]` / `max-h-[75dvh]` (`+page.svelte`, `MediaDashboard.svelte`, `MediaScannerModal.svelte`, `PairingModal.svelte`, `EnrollRootModal.svelte`, `EditRootModal.svelte`).
  - `FileExplorer.svelte`, `AdminConsole.svelte`, `MediaDashboard.svelte`, `StorageStudio.svelte`, `PlatformHub.svelte`, & `VideoPlayer.svelte`: Added progressive secondary-column hiding (`hidden sm:table-cell` / `hidden md:table-cell` / `hidden lg:table-cell`) across data tables, wrapped section action headers cleanly, and refactored `#umh-player-root` playback controls (`flex-wrap`, `hidden sm:block` volume slider, compact mobile gaps).
- **Verification:**
  - Frontend: `npm run check` (`0` errors, `0` warnings), `npm test` (`8` test files, `77/77` passed), and `npm run build` exited `0`.
  - Backend: `cargo build -p umh-host` re-packed updated static assets cleanly (`exit 0`).
  - Live Headless Edge CDP: Passed `15 / 15` viewport checks (`overflowX: false`, `headerHeight: 65px`, `wrappedLinks: 0`) across `#media`, `#storage`, `#files`, `#platform`, and `#admin` on Desktop (`1440x900`), **200% Zoom (`720x450`, `deviceScaleFactor: 2`)**, and Mobile (`375x812`, `deviceScaleFactor: 3`), captured in `26_subphase_3_1_1_desktop.png`, `27_subphase_3_1_1_zoom_200pct.png`, and `28_subphase_3_1_1_mobile_375.png`.
- **Course-Correction Check:**
  - Visual screenshot inspection (`28_subphase_3_1_1_mobile_375.png`) caught Quick Jump pills wrapping onto 3 vertical lines on mobile; added `whitespace-nowrap shrink-0` immediately and re-verified clean single-row mobile pills. Held Flutter responsive/10-foot work strictly out of scope for Subphase 3.1.2.

### Stage 3 → Phase 3.1 → Subphase 3.1.2: Cross-Platform Breakpoints & Focus Parity (Desktop / Mobile / TV Flutter Clients)
- **Status:** ✅ Completed (Time Budget: `20 min` | Actual: `14 min`) — **Stage 3: Responsive Multi-Device UI Delivered (`100%`)**
- **Design & Implementation:**
  - `packages/client_core/lib/src/ui/responsive_breakpoints.dart` & `client_core.dart`: Created shared `UmhResponsive` helper and `UmhLayoutTier` breakpoints (`compact < 600dp`, `medium < 960dp`, `expanded < 1440dp`, `wide >= 1440dp`), responsive `gridMaxExtent`, 10-foot `tvHorizontalOverscan` & `tvScaleForWidth`, and OS reduced-motion `animationDuration` checks.
  - **Desktop Client (`apps/desktop`):** Fixed broken TypeScript-style optional-call syntax (`onNavigate?.call(...)`) in `desktop_hub_view.dart` that had blocked compilation, replaced static summary rows with adaptive `LayoutBuilder` stacking, adapted `desktop_shell.dart` to render a bottom `NavigationBar` (`< 600dp`), compact rail (`600..959dp`), or expandable sidebar (`>= 960dp`) with `Focus(autofocus: true)`, `ReadingOrderTraversalPolicy`, and `Ctrl+1..5` shortcuts, fixed `CustomTitlebar` narrow truncation, wrapped toolbars in `desktop_media_view.dart` / `desktop_files_view.dart`, added `Semantics` + keyboard focus highlights in `desktop_sidebar.dart`, and added `DesktopTheme.lightTheme`.
  - **Mobile Client (`apps/mobile`):** Added `AppTheme.lightTheme`, upgraded `mobile_shell.dart` to `UmhResponsive` breakpoints (compact bottom bar, tablet rail, expanded `extended: true` rail) + `ReadingOrderTraversalPolicy` + `SafeArea`, replaced fixed 2-column grids in `media_screen.dart` with `UmhResponsive.gridMaxExtent`, replaced non-focusable `GestureDetector` chips with focus-aware `InkWell`, and wrapped capacity metrics in `storage_screen.dart` (`Wrap`) for `2x` text scaling safety.
  - **TV Client (`apps/tv`):** Added `TvTheme.highContrastTheme`, updated `dpad_focus_builder.dart` with reduced-motion duration checks and `Semantics(button: true, focused: ...)`, scaled `tv_home_screen.dart`, `tv_hero_spotlight.dart`, and `tv_swimlane.dart` cleanly across 720p/1080p/4K viewports with `tvHorizontalOverscan` margins, and wrapped the TV `Refresh Library` action in `DPadFocusBuilder`.
- **Verification:**
  - `flutter analyze` passed with zero issues across `packages/client_core`, `apps/desktop`, `apps/mobile`, and `apps/tv`.
  - `flutter test` passed cleanly across all workspaces: `packages/client_core` (`54 / 54`, including `responsive_breakpoints_test.dart`), `apps/desktop` (`4 / 4`, verifying compact split-window `NavigationBar` + `Ctrl+4` keyboard routing), `apps/mobile` (`4 / 4`, verifying extended tablet rail + `2.0x` font scaling), and `apps/tv` (`3 / 3`, verifying `1280x720` scaling + `disableAnimations` compliance).
- **Course-Correction Check:**
  - Running the real `flutter test` baseline caught an inherited compile error in `apps/desktop/lib/screens/desktop_hub_view.dart` plus a 47px `CustomTitlebar` overflow at `520px` width; resolved both immediately and verified across all four Dart packages without spilling into Stage 4 functional enhancements.

### Stage 4 → Phase 4.1 → Subphase 4.1.1: Embedded MKV Subtitle/Audio Track Switching, Mark Played/Unplayed & Photo Previews
- **Status:** ✅ Completed (Time Budget: `25 min` | Actual: `21 min`)
- **Design & Implementation:**
  - `crates/umh-api/src/routes/streaming.rs` & `crates/umh-streaming/src/matrix.rs`: Added `#[serde(default)]` to `PlaybackRequestOptions`, extended `StartSessionResponse` with `audio_streams`, `subtitle_streams`, `selected_audio_index`, and `selected_subtitle_index`, wired explicit audio track mapping (`-map 0:<idx>`) into FFmpeg HLS workers, and replaced the placeholder `get_subtitles` stub with live FFmpeg WebVTT extraction + scratch caching (`subtitles/{media_id}_{stream_index}.vtt`) + `.srt`/`.vtt` external sidecar support and readable bitmap-codec fallback cues.
  - `crates/umh-media/src/watch_history.rs` & `crates/umh-api/src/routes/media.rs`: Added `WatchHistoryManager::get_profile_history`, `GET /api/v1/media/watch-history`, and `GET /api/v1/media/photos/{photo_id}/file` (token-authenticated via shared `authenticate_stream_request` with MIME inference).
  - `apps/web/src/lib/{types/streaming.ts, api/streaming.ts, api/media.ts, stores/player.svelte.ts, stores/media.svelte.ts}` & components (`VideoPlayer.svelte`, `MediaDashboard.svelte`): Wired dynamic Audio (`switchAudioTrack` preserving playback position via `replace_session_id`) & Subtitle/CC (`<track kind="subtitles">` + `textTracks` mode) track dropdown menus, watch-status checkmarks (`PosterCard` + `Played` pills + `Mark Played` / `Mark Unplayed` actions), real `<img src="/api/v1/media/photos/.../file">` thumbnails, and full-size Photo Lightbox preview modal with Download Original link.
- **Verification:**
  - Backend: `cargo clippy -p umh-media -p umh-streaming -p umh-api --all-targets -- -D warnings` exited `0`; `cargo test -p umh-media -p umh-streaming -p umh-api` passed all suites including `test_watch_history_list_and_photo_file_endpoint` (`media_tests`) and `test_session_returns_track_lists_and_sidecar_vtt_subtitles` (`streaming_tests`); `cargo build -p umh-host` succeeded.
  - Frontend: `npm run check` (`0` errors, `0` warnings), `npm test` (`8` test files, `79 / 79` passed), and `npm run build` exited `0`.
  - Live E2E (`umh-host` + Edge CDP on `D:\video`): Loaded real 2848×1678 PNG photo preview & lightbox (`29_subphase_4_1_1_photo_lightbox.png`), toggled `Mark Played` / `Unplayed` on Ben 10 Episode 1, opened `#umh-player-root` showing live `CC` & `Audio: ENG` track menus (`30_subphase_4_1_1_player_tracks.png`), and extracted 13,627 bytes of live WebVTT cues from Ben 10 MKV stream `#2` (`SubRip`), with `active_transcodes: 0` post-close.
- **Course-Correction Check:**
  - Integration testing spotted `PlaybackRequestOptions` rejecting partial track selection JSON with HTTP `422` (`#[serde(default)]` added), and visual inspection of `29_subphase_4_1_1_photo_lightbox.png` caught `"Invalid Date"` on non-ISO scanner timestamps (`Date.parse` guard applied before final rebuild). Kept disk `statvfs`, auto-rescan, and batch transfers out of scope for Subphase 4.1.2.

### Stage 4 → Phase 4.1 → Subphase 4.1.2: Real OS Disk Capacity Telemetry (`statvfs`/Win32), Incremental Auto-Rescan & Batch Transfers
- **Status:** ✅ Completed (Time Budget: `20 min` | Actual: `16 min`) — **Stage 4: High-Value Functional Enhancements Delivered (`100%`)**
- **Design & Implementation:**
  - `crates/umh-storage/src/manager.rs`: Implemented `StorageStudioManager::probe_os_disk_capacity(path: &Path)` (`#[forbid(unsafe_code)]`, querying `[IO.DriveInfo]` on Windows and `df -k -P` / `statvfs` on Unix), wiring live volume capacity across `enroll_root`, `load_persisted_roots`, and `probe_root`.
  - `crates/umh-api/src/{state.rs, routes/media.rs, routes/storage.rs}` & `services/host/src/main.rs`: Added `scanned_file_mtimes` incremental cache, unified `run_media_scan` helper with `mtime`-based skip optimization, background scan trigger on storage root enrollment (`POST /api/v1/storage/roots`), and startup + configurable periodic (`UMH_AUTO_RESCAN_SECS`, default `300s`) incremental auto-rescan loop in `umh-host`.
  - `apps/web/src/lib/stores/files.svelte.ts` & `FileExplorer.svelte`: Added batch selection state (`selectedPaths`, `toggleSelectAll`), bounded concurrent chunked `uploadFiles(..., concurrency = 2)`, bearer-authenticated `downloadSelected()`, `deleteSelected()`, table selection checkboxes, and interactive Batch Selection Action Bar.
- **Verification:**
  - Backend: `cargo clippy -p umh-storage -p umh-media -p umh-api -p umh-host --all-targets -- -D warnings` passed with zero warnings; `cargo test -p umh-storage -p umh-media -p umh-api` passed all suites including `test_real_os_disk_capacity_probe_reports_volume_space` (`storage_tests`) and `test_incremental_scan_skips_unchanged_files` (`media_tests`); `cargo build -p umh-host` exited `0`.
  - Frontend: `npm run check` (`0` errors, `0` warnings), `npm test` (`8` test files, `80 / 80` passed including batch selection/delete tests in `tests/files_explorer.test.ts`), and `npm run build` exited `0`.
  - Live E2E (`umh-host` + Edge CDP on `D:\video`): Verified real `D:` volume telemetry (`214,748,360,704` bytes total, `2,526,404,608` bytes used, `212,221,956,096` bytes available), automatic startup indexing scan (`11 discovered / 11 probed`), subsequent incremental rescan (`0 probed / 11 skipped`), and `#files` interactive Batch Selection Bar (`31_subphase_4_1_2_storage_real_disk.png`, `32_subphase_4_1_2_files_batch_bar.png`).
- **Course-Correction Check:**
  - Full API integration testing caught `quota_bytes: 500` in `test_chunked_upload_staging_and_atomic_commit` failing with `403` when host drive usage exceeded the tiny test quota; adjusted custom quota calculation (`avail = quota.min(os_avail)`) cleanly so sandbox quotas remain deterministic while physical drives report live OS space. Kept LAN device discovery (`mDNS`/`SSDP`/`Cast`) deferred to Stage 5 (`5.1.1`).

### Stage 5 → Phase 5.1 → Subphase 5.1.1: LAN Device Discovery Service (mDNS / SSDP / DLNA / Cast Targets) & UI Picker
- **Status:** ✅ Completed (Time Budget: `25 min` | Actual: `16 min`)
- **Design & Implementation:**
  - `crates/umh-networking/src/casting.rs` & `lib.rs`: Built pure-Rust (`#![forbid(unsafe_code)]`) LAN Cast / Smart TV discovery engine (`CastDiscoveryService`, `CastProtocol`, `CastTarget`, `RegisterCastTargetRequest`, `DiscoverCastResponse`) running concurrent bounded UDP probes across SSDP/UPnP (`239.255.255.250:1900` for `MediaRenderer:1`, `dial:1`, `AVTransport:1` + HTTP UPnP XML descriptor enrichment for `<friendlyName>`, `<manufacturer>`, `<modelName>`, `AVTransport` `<controlURL>`) and mDNS (`224.0.0.251:5353` for `_googlecast._tcp.local.`, `_androidtvremote2._tcp.local.`, `_airplay._tcp.local.`, `_umh._tcp.local.`), filtering out non-media `InternetGatewayDevice` routers and supporting manual TV/receiver target registration.
  - `crates/umh-api/src/state.rs`, `routes/casting.rs`, `routes/mod.rs`, `router.rs`, & `tests/casting_tests.rs`: Wired `cast_discovery` into `AppState` and exposed authenticated REST endpoints `GET /api/v1/cast/targets`, `POST /api/v1/cast/discover`, `POST /api/v1/cast/targets`, and `DELETE /api/v1/cast/targets/{id}`.
  - `apps/web`: Created typed contracts (`lib/types/casting.ts`), API client (`lib/api/casting.ts`), Svelte 5 store (`lib/stores/casting.svelte.ts`), interactive target picker (`lib/components/casting/CastPickerModal.svelte` mounted in `routes/+page.svelte` with `Scan LAN` and `+ Add TV IP`), and integrated Cast trigger buttons into `Header.svelte` and `VideoPlayer.svelte`. Added Vitest coverage (`tests/casting_ui.test.ts`).
- **Verification:**
  - Frontend: `npm run check` (`0` errors, `0` warnings), `npm test` (`9` test files, `82/82` passed), and `npm run build` exited `0`.
  - Backend: `cargo clippy -p umh-networking -p umh-api -p umh-host --all-targets -- -D warnings`, `cargo test -p umh-networking` (`63/63` passed across unit + integration targets), `cargo test -p umh-api --test casting_tests`, and `cargo build -p umh-host` all exited `0`.
  - Live E2E (`umh-host` + Edge CDP): Live SSDP sweep caught real TP-Link `Archer C6U` `InternetGatewayDevice` gateway response; added router filtering and re-verified (`LIVE_LAN_DISCOVER` returned `0` false-positive routers across 6 probed protocols in `467 ms`), verified Cast Picker modal open, manual Google TV target creation (`192.168.1.90:6466`), active selection banner, and screenshot `33_subphase_5_1_1_cast_picker.png`.
- **Course-Correction Check:**
  - Live hardware sweep surfaced UPnP `InternetGatewayDevice` router contamination in SSDP replies; tightened `parse_ssdp_response`, `parse_dlna_device_xml`, and `probe_ssdp` search targets so only media receivers (`MediaRenderer`, `AVTransport`, `DIAL`, Chromecast, Android TV, AirPlay, UMH Receiver) appear in the UI picker. Kept remote playback handover & session control cleanly deferred to Subphase `5.1.2`.

### Stage 5 → Phase 5.1 → Subphase 5.1.2: Remote Playback Handover, WebSocket Media Session Control & Cross-Device Sync
- **Status:** ✅ Completed (Time Budget: `25 min` | Actual: `18 min`) — **Stage 5: TV & Casting Ecosystem Delivered (`100%`)**
- **Design & Implementation:**
  - `crates/umh-networking/src/casting.rs` & `lib.rs`: Added pure-Rust DLNA UPnP `AVTransport:1` SOAP control builders (`build_dlna_soap_set_av_transport_uri`, `build_dlna_soap_action` for `Play`/`Pause`/`Stop`/`Seek`, `format_dlna_duration_hms`, and bounded TCP HTTP `dispatch_dlna_soap_command`).
  - `crates/umh-api/src/ws/{events.rs,mod.rs}`, `state.rs`, `routes/casting.rs`, & `tests/casting_tests.rs`: Added `CastSessionStatePayload` (`WsEventPayload::CastSessionState(Box<CastSessionStatePayload>)` broadcasting on `cast:<target_id>`), wired `AppState::cast_sessions`, and exposed `POST /api/v1/cast/handover`, `GET /api/v1/cast/sessions`, `GET/DELETE /api/v1/cast/sessions/{id}`, and `POST /api/v1/cast/sessions/{id}/control` synchronizing remote state, DLNA SOAP transport, watch history bookmarks, and real-time WebSocket pushes.
  - `apps/web/src/lib/{types/events.ts,api/ws.ts}`: Fixed WebSocket client wire framing (`{ action, data }`) and server `Event` payload envelope unwrapping (`message.data ?? message`) so `wsClient` achieves live `authenticated` (`Sync Active`) state and real-time `cast:*` pub/sub synchronization while keeping backward compatibility with flat test envelopes.
  - `apps/web/src/lib/{types/casting.ts,api/casting.ts,stores/casting.svelte.ts}`, `components/casting/{CastPickerModal.svelte,CastMiniBar.svelte}`, `components/player/VideoPlayer.svelte`, `routes/+page.svelte`, & `tests/casting_ui.test.ts`: Added instant `"Cast Here"` / `"Cast Playing Video"` handover, remote Play/Pause/Seek/Skip/Volume/Mute/Stop controller (`CastPickerModal` + docked `CastMiniBar` + `#umh-player-root` theater remote overlay), automatic local `<video>` pause on handover, and `"Resume Here"` / `"Pull Back"` local resumption. Extracted shared `formatCastTime` helper.
- **Verification:**
  - Frontend: `npm run check` (`svelte-check`: `0` errors, `0` warnings), `npm test` (`9` test files, `83/83` passed including cross-device WS sync specs), and `npm run build` exited `0`.
  - Backend: `cargo clippy --workspace --all-targets -- -D warnings` (`0` warnings), `cargo test -p umh-networking` (`64/64` passed across `32` lib + `32` integration tests), `cargo test -p umh-api --test casting_tests --test ws_tests --test web_assets_tests` (`14/14` passed), and `cargo build -p umh-host` exited `0`.
  - Live E2E (`umh-host` + Edge CDP): Verified live WebSocket authentication (`WS_SYNC_ACTIVE: true`), `Ben 10 — Episode 1` playback + handover to `"Living Room Google TV"`, active remote controller modal (`34_subphase_5_1_2_cast_handover_remote.png`), theater remote overlay + local video auto-pause + `Pause TV` toggle (`35_subphase_5_1_2_player_cast_overlay.png`), and clean session/target teardown (`CLEANUP_SESSIONS_REMAINING: 0`).
- **Course-Correction Check:**
  - Discovered two critical integration defects during execution & live visual audit: (1) `apps/web/src/lib/api/ws.ts` used `{ type }` instead of the Rust hub's `{ action, data }` wire envelope (`Sync Active` WS verification fixed it), and (2) `Button variant="secondary"` inside `#umh-player-root` inherited light theme surfaces under white theater text, caught cleanly in screenshot `35_subphase_5_1_2_player_cast_overlay.png` and replaced with high-contrast dark theater buttons. Both resolved within the subphase budget.
