# Universal Media Hub (UMH) — Open Source Licensing & Third-Party Notices

```
Universal Media Hub (UMH)
Copyright (c) 2026 Universal Media Hub Contributors
Licensed under either of:
  * Apache License, Version 2.0 (LICENSE-APACHE or http://www.apache.org/licenses/LICENSE-2.0)
  * MIT license (LICENSE-MIT or http://opensource.org/licenses/MIT)
at your option.
```

---

## 1. Primary License Declaration

Universal Media Hub is dual-licensed under the **Apache License, Version 2.0** and the **MIT License**. You may choose either license at your option for using, distributing, or modifying this software.

SPDX-License-Identifier: `Apache-2.0 OR MIT`

---

## 2. Copyleft License Isolation & Architectural Safety (`AMB-05`, `ADR-007`)

Universal Media Hub leverages third-party multimedia tools, notably **FFmpeg** (licensed under LGPL v2.1+ / GPL v2+ depending on build options).

In accordance with Architectural Decision Record **`ADR-007`** and project engineering contract **`AMB-05`**:
1. **Zero Linking:** Neither the Rust backend daemons (`umh-host`, `umh-relay`) nor any workspace crates are statically or dynamically linked to FFmpeg libraries (`libavcodec`, `libavformat`, etc.).
2. **Subprocess Pipe Isolation:** Transcoding and remuxing tasks execute exclusively via isolated child processes invoking the standalone `ffmpeg` executable.
3. **Communication Boundary:** All communication occurs over anonymous standard OS pipes (`stdin`/`stdout`) and filesystem scratch directories (`.umh-transcode`).
4. **Proprietary & Copyleft Integrity:** This clean architectural boundary ensures full compliance with LGPL v2.1 / GPL requirements without imposing copyleft viral encumbrances on user libraries, host daemons, or client applications.

---

## 3. Key Third-Party Components & Acknowledgments

| Component | Upstream Project | License | Usage Classification |
| :--- | :--- | :--- | :--- |
| **Rust Toolchain & Standard Library** | [rust-lang.org](https://www.rust-lang.org/) | Apache-2.0 / MIT | Host runtime & compiler |
| **Tokio** | [tokio.rs](https://tokio.rs/) | MIT | Asynchronous runtime |
| **Axum** | [tokio.rs/axum](https://github.com/tokio-rs/axum) | MIT | REST API & WebSocket routing |
| **BLAKE3** | [github.com/BLAKE3-team/BLAKE3](https://github.com/BLAKE3-team/BLAKE3) | CC0-1.0 / Apache-2.0 | Cryptographic hashing & audit logs |
| **SQLite (rusqlite/sqlx)** | [sqlite.org](https://sqlite.org/) | Public Domain | Metadata & catalog storage |
| **Wasmtime** | [wasmtime.dev](https://wasmtime.dev/) | Apache-2.0 | WebAssembly plugin sandbox |
| **Svelte & SvelteKit** | [svelte.dev](https://svelte.dev/) | MIT | Embedded Web Application SPA |
| **Flutter SDK** | [flutter.dev](https://flutter.dev/) | BSD-3-Clause | Mobile, Desktop & TV clients |
| **Scalar API Explorer** | [scalar.com](https://scalar.com/) | MIT | Interactive documentation UI |
| **FFmpeg** | [ffmpeg.org](https://ffmpeg.org/) | LGPL v2.1+ / GPL v2+ | Subprocess video transcode engine |

---

## 4. First-Party Client SDKs & Tooling

Universal Media Hub publishes official, zero-dependency client libraries under the same dual `Apache-2.0 OR MIT` terms:
- **TypeScript Client SDK:** `@universalmediahub/sdk` (`packages/sdk-ts`)
- **Python Client SDK:** `universalmediahub-py` (`packages/sdk-py`)
- **Rust Client SDK:** `umh-sdk` (`crates/umh-sdk`)
- **WebAssembly PDK:** `umh-pdk` (`crates/umh-pdk`)
- **Developer CLI:** `umh-cli` (`crates/umh-cli`)

---

## 5. Software Bill of Materials (SBOM)

A standardized Software Bill of Materials in **SPDX 2.3 JSON format** is generated for every release using `scripts/generate_sbom.py`. The canonical document is maintained at [`SPDX-2.3-SBOM.json`](file:///g:/universalMediaHub/SPDX-2.3-SBOM.json).

---

## 6. Security Researcher Hall of Fame

We extend our sincere gratitude to ethical security researchers and community contributors who responsibly report vulnerabilities in accordance with [`SECURITY.md`](file:///g:/universalMediaHub/SECURITY.md):
- *Universal Media Hub Core Security Team*
- *(Open for future responsible disclosures)*

---

## 7. Supply Chain Audit Certification

All Rust dependencies in the workspace are verified against security advisories, vulnerability registries, and approved licensing policies using `cargo-deny`. Prohibited copyleft licenses (AGPL, GPL within linked binary tree) are strictly disallowed by [`deny.toml`](file:///g:/universalMediaHub/deny.toml).
