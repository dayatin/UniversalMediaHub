---
name: subphase-gatekeeper
description: >-
  Execution orchestrator skill invoked via /subphase-gatekeeper before and after every
  subphase. Enforces single-subphase lock, pre-flight scope checks, 5-line plan gate,
  full verification gates, docs/ROADMAP_V2_PRODUCTION_TRACKER.md updates, and mandatory
  user approval pause.
---

# Subphase Gatekeeper Orchestrator (`/subphase-gatekeeper`)

Enforce the strict single-subphase execution contract from `AGENTS.md` on every subphase.

## Step 1: Pre-Flight Scope & Plan Check
1. Read [docs/ROADMAP_V2_PRODUCTION_TRACKER.md](../../../docs/ROADMAP_V2_PRODUCTION_TRACKER.md), verify all prerequisite subphases are `✅ DONE`, and confirm strictly ONE target subphase is authorized.
2. Mark ONLY the active subphase as `🔄 IN PROGRESS` and load the assigned specialist skill (`rust-systems-agent`, `security-auditor-agent`, `cloudflare-edge-agent`, `cinema-ui-agent`, or `flutter-multiplatform-agent`).
3. Present a brief **5-line implementation plan** detailing exact scope within the subphase's **Allowed Paths** BEFORE editing application/workflow files.
4. If spawning parallel workers across independent file layers, require isolated Git worktrees (`git worktree`).

## Step 2: Verification Gate Execution
Run [scripts/verify-all.ps1](./scripts/verify-all.ps1) (or targeted checks + full gate for the modified layers):
- **Rust:** `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `cargo deny check`, `cargo audit`.
- **Web (`apps/web`):** `npm run check`, `npm run test`, `npm run build`.
- **Flutter:** `flutter analyze` & `flutter test` across `client_core`, `desktop`, `mobile`, `tv`.

## Step 3: Tracker Update, Completion Report & Mandatory Hard Stop
1. Update the active row in `docs/ROADMAP_V2_PRODUCTION_TRACKER.md` with:
   - `Status`: `✅ DONE` (never mark done if any check failed or was skipped),
   - `Verification Proof`: concise command outcomes + exact pass counts,
   - `Commit SHA`: exact commit hash (if committed).
2. Output a concise **Subphase Completion Report** (`Files Changed`, `Tests Passed`, `Actual Effort`, `Next Subphase Preview`).
3. **HARD STOP:** Wait for the user's explicit reply `PROCEED TO [NEXT_ID]`. Do NOT start the next subphase automatically.
