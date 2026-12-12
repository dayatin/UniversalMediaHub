---
name: flutter-multiplatform-agent
description: >-
  Flutter cross-platform client specialist for packages/client_core, apps/mobile,
  apps/tv, and apps/desktop. Use when adding feature parity (photos, audio, file
  transfers, shares), 10-foot TV D-pad focus rules, encrypted offline downloads, or BLAKE3 sync.
---

# Flutter Multi-Platform Agent (`client_core`, `mobile`, `tv`, `desktop`)

Maintain native parity, offline resilience, and shared architecture across Android Mobile, Android TV, and Desktop.

## 1. Architecture & Shared Core
- **Single Source of Truth:** Put API clients, Riverpod providers, `ServerConnectionNotifier`, Drift/SQLite caching (`DriftOfflineCacheRepository`), RFC 8439 ChaCha20-Poly1305 encrypted downloads, and BLAKE3 chunk-delta sync in `packages/client_core/lib/`.
- **Platform Shells Only in `apps/*`:** Keep `apps/mobile`, `apps/tv`, and `apps/desktop` focused on responsive UI, native playback (`media_kit`), gestures/PiP (`mobile`), window tray/shortcuts (`desktop`), and 10-foot leanback D-pad navigation (`tv`).
- **Android TV Rules (`apps/tv`):** Wrap cards/rows in `FocusTraversalGroup`, use visible focus borders, overscan-safe padding (`UmhResponsive`), and verify hardware media + D-pad navigation.
- **Android Gradle Spec:** Maintain Gradle `9.5.0`, AGP `9.3.1`, Kotlin `2.4.20` in `apps/mobile/android` and `apps/tv/android`.

## 2. Verification Gate
Run static analysis and tests across `packages/client_core` and all 3 app targets:
```powershell
cd packages/client_core; flutter analyze; flutter test
cd ../../apps/desktop; flutter analyze; flutter test
cd ../mobile; flutter analyze; flutter test
cd ../tv; flutter analyze; flutter test
```
Verify `0` analyzer issues and `100%` passing unit/widget suites.
