# Contributing to Universal Media Hub (UMH)

Thank you for your interest in contributing to Universal Media Hub (UMH)! We are excited to collaborate with engineers, designers, security researchers, and technical writers to build the premier self-hosted personal media streaming and remote file-access platform.

---

## 1. Code of Conduct

All contributors and participants are expected to adhere to the [UMH Code of Conduct](file:///g:/universalMediaHub/CODE_OF_CONDUCT.md). Please report any violations to `conduct@universalmediahub.org`.

---

## 2. Setting Up Your Development Environment

### 2.1 Prerequisites
- **Rust Toolchain:** Version 1.85.0 or later (`rustup update stable`).
- **WebAssembly Target:** `rustup target add wasm32-wasip1`.
- **Node.js & npm:** Node.js v20+ and npm v10+ (for SvelteKit web client and TypeScript SDK).
- **Python:** Python 3.10+ (for Python SDK testing and release scripts).
- **Cargo Deny:** `cargo install --locked cargo-deny` (for supply chain and license audits).

### 2.2 Clone the Repository
```bash
git clone https://github.com/universalMediaHub/universalMediaHub.git
cd universalMediaHub
```

### 2.3 Verify Build & Test Harness
Run the master verification script to ensure everything builds and tests cleanly:
- On Windows (PowerShell):
  ```powershell
  .\scripts\check.ps1
  ```
- On Linux / macOS (Bash):
  ```bash
  ./scripts/check.sh
  ```

---

## 3. Contribution Workflow

### 3.1 Branching Strategy
Create a feature or fix branch from `main`:
- `feat/short-description`: New features or enhancements.
- `fix/short-description`: Bug fixes and defect remediations.
- `docs/short-description`: Documentation updates.
- `refactor/short-description`: Code refactoring without behavioral alterations.

### 3.2 Conventional Commits
We follow the [Conventional Commits](https://www.conventionalcommits.org/) specification:
```text
<type>(<scope>): <short description>

[optional body explaining context and rationale]

[optional footer, e.g. Closes #123]
```
Common types: `feat`, `fix`, `docs`, `style`, `refactor`, `perf`, `test`, `build`, `ci`, `chore`.

---

## 4. Coding Standards & Architectural Invariants

### 4.1 Rust Backend Crates
- **Forbid Unsafe Code:** All first-party Rust code must enforce `#![forbid(unsafe_code)]` at the crate root.
- **Zero Warnings:** Code must compile with zero warnings under `cargo clippy --workspace --all-targets -- -D warnings`.
- **Formatting:** Code must strictly pass `cargo fmt --all -- --check`.
- **Error Handling:** Do not use `unwrap()` or `expect()` in production library code. Use typed, context-rich errors via `thiserror` and return `Result<T, E>`.
- **Resource Bounds:** Never create unbounded channels or unbounded in-memory buffers. Enforce backpressure and bounded queues (64 to 1,024 items).

### 4.2 Web & Client Applications
- **TypeScript Strict Mode:** All frontend code must pass strict type checking (`tsc --noEmit`).
- **Zero Runtime Dependencies for SDKs:** The official SDKs (`@universalmediahub/sdk`, `universalmediahub-py`) must maintain zero third-party runtime dependencies.
- **Accessibility:** Web and TV interfaces must adhere to WCAG 2.2 AA and provide 100% 5-way D-pad remote focus traversal.

---

## 5. Submitting Pull Requests

Before opening a PR, ensure all pre-commit verification gates pass:
```powershell
.\scripts\check.ps1
```

### Pull Request Checklist
1. All unit tests, integration drills, and benchmarks pass.
2. Code formatting (`cargo fmt`) and Clippy (`-D warnings`) pass with 0 errors.
3. License and dependency supply-chain audit (`cargo deny`) passes.
4. Any new or modified public APIs are documented in [`docs/developer/API_REFERENCE.md`](file:///g:/universalMediaHub/docs/developer/API_REFERENCE.md) and covered in the OpenAPI specification.
5. Related issues or RFCs are linked in the PR description.
