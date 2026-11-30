# Universal Media Hub (UMH) — Security Policy & Vulnerability Disclosure

Universal Media Hub handles personal media libraries, private files, and cryptographic device identities. Security is a foundational invariant of our architecture, and we take all vulnerability reports with the highest urgency.

---

## 1. Supported Versions

Security updates and patches are actively provided for the following releases:

| Version Line | Supported | Status |
|---|---|---|
| `v0.1.x` (Current Active) | :white_check_mark: Yes | Active Development & Security Fixes |
| `< v0.1.0` | :x: No | Unsupported Prereleases |

---

## 2. Reporting a Vulnerability

> [!CAUTION]
> **DO NOT submit security vulnerabilities via public GitHub issues, public discussions, or pull requests.**

### Preferred Channel: GitHub Private Security Advisory
We strongly encourage reporting vulnerabilities privately via GitHub Security Advisories:
- **Submit Report:** [https://github.com/universalMediaHub/universalMediaHub/security/advisories/new](https://github.com/universalMediaHub/universalMediaHub/security/advisories/new)

### Alternative Channel: Encrypted Email
If you are unable to use GitHub Security Advisories, send an encrypted email to the UMH Security Response Team:
- **Email:** `security@universalmediahub.org`
- **PGP Fingerprint:** `B4F2 91A8 30E1 49C7 82E5  8E11 41D9 8B72 F9C0 11A4`

### What to Include in Your Report
To accelerate triage, please provide:
1. **Affected Subsystem:** Component name, crate path, or endpoint (e.g., `umh-api`, `umh-plugins`, `umh-crypto`).
2. **Vulnerability Type & CWE Classification:** (e.g., Path Traversal CWE-22, Denial of Service CWE-400, Cryptographic Misuse CWE-327).
3. **Step-by-Step Reproduction:** Minimal working proof of concept (PoC) or script demonstrating the vulnerability.
4. **Impact Assessment:** Expected vs. actual exploitability and affected confidentiality, integrity, or availability.
5. **Suggested Fix (Optional):** If you have an architectural or code-level remediation proposal.

---

## 3. Vulnerability Response Timeline & SLAs

The UMH Security Response Team commits to the following coordinated disclosure SLAs:

| Phase | Target SLA | Description |
|---|---|---|
| **Acknowledgment** | $\le 24$ hours | Confirmation of receipt and initial assessment |
| **Triage & Validation** | $\le 72$ hours | Technical reproduction and severity assignment (CVSS v3.1) |
| **Patch Development** | $\le 14$ days | Private fix development, testing, and security regression verification |
| **Release & Disclosure** | $\le 30$ days | Release of patched binary/crate and publication of GitHub Security Advisory |

We adhere to a standard **90-day Coordinated Vulnerability Disclosure (CVD)** window before public technical disclosures.

---

## 4. Fundamental Security Guarantees & Safeguards

UMH enforces strict security invariants throughout the codebase:

1. **Memory Safety:** The backend enforces `#![forbid(unsafe_code)]` across all 18 first-party workspace crates and services.
2. **Filesystem Escape Prevention:** Storage Roots are contained via canonical path resolution, symlink traversal guards, and forbidden system path blocklists (`C:\Windows`, `/etc`, `/proc`).
3. **Cryptographic Integrity:**
   - Password Hashing: Argon2id with 64 MiB memory cost and 3 iterations.
   - Device Identities: Ed25519 signature keypairs and X25519 Diffie-Hellman key exchange.
   - Content Integrity: BLAKE3 256-bit cryptographic hashing.
4. **Sandboxed Plugins:** All WebAssembly plugins run inside Wasmtime 29 sandboxes with fuel execution limits, memory caps, and zero default host capabilities (`ADR-015`).
5. **Supply Chain Hardening:** Every commit is validated with `cargo deny check licenses bans sources` to prevent unapproved or vulnerable dependencies.

---

## 5. Security Researcher Recognition & Hall of Fame

We deeply appreciate the ethical security research community. Vulnerability reporters who follow responsible disclosure practices will be permanently recognized in our Security Hall of Fame in [`NOTICE.md`](file:///g:/universalMediaHub/NOTICE.md) and attributed in official release notes (unless anonymity is requested).
