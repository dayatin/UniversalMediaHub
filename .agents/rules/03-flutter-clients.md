---
trigger: glob
globs: ["apps/mobile/**/*", "apps/tv/**/*", "apps/desktop/**/*", "packages/client_core/**/*"]
---

# Flutter Multi-Platform Client Rules

1. **Shared Core Single Source of Truth:** All API clients, authentication/session logic, server discovery (`ServerConnectionNotifier`), playback controllers, Drift offline SQLite caching, ChaCha20-Poly1305 encrypted downloads, and BLAKE3 sync engines MUST reside in `packages/client_core/`—never duplicate business logic inside `apps/mobile`, `apps/tv`, or `apps/desktop`.
2. **Android TV 10-Foot & D-Pad Focus Rules (`apps/tv`):** Every interactive tile, header action, and modal control MUST support keyboard/D-pad navigation (`FocusTraversalGroup`, visible focus rings, `autofocus` entry points, overscan-safe padding via `UmhResponsive`).
3. **Offline-First & Encrypted Storage:** Cache catalog metadata cleanly in Drift/SQLite (`DriftOfflineCacheRepository`), stream downloaded `.umh` media through RFC 8439 ChaCha20-Poly1305 decryption, and reconcile progress/watch history automatically when connectivity resumes.
4. **Host Fingerprint Verification:** Remote Hub connection flows (`showServerConnectDialog`, `umh://connect`) MUST surface and verify the target host's `UMH-DEV-...` identity fingerprint before persisting credentials.
5. **Android Build Compatibility & Gate:** Keep `apps/mobile/android` and `apps/tv/android` aligned with Flutter stable (`Gradle >= 9.5.0`, `AGP >= 9.3.1`, `Kotlin >= 2.4.20`). Run `flutter analyze` and `flutter test` across `packages/client_core` and all `apps/*`.
