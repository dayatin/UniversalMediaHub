# Universal Media Hub (UMH) — Phase 1.2 Cryptography Baseline Sign-Off & Lock
**Document ID:** `UMH-DOC-1.2.5`  
**Baseline Identifier:** `UMH-CRYPTO-BASELINE-V1.0`  
**Stage / Phase / Subphase:** Stage 1 (Project Scaffolding & Core Infrastructure) → Phase 1.2 (Core Cryptography & Secure Pairing Engine) → **Subphase 1.2.5**  
**Status:** `DELIVERED & AWAITING_APPROVAL`  
**Lead Sign-Off Authority:** Principal Architect, Cryptography / Security Lead, Rust Backend Lead & QA Lead  
**Effective Date:** 2026-11-29  

---

## 1. Executive Summary & Cryptography Baseline Lock

Phase 1.2 (Core Cryptography & Secure Pairing Engine) of **Universal Media Hub (UMH)** is complete. Across five sequential, rigorous subphases (`1.2.1` through `1.2.5`), the complete cryptographic identity, keystore persistence, zero-trust pairing handshake state machine, BLAKE3 hash-chained tamper-evident audit logging, known-answer test suites, malformed input fuzzing, and high-performance benchmarking have been constructed, audited, and verified against the 97 immutable requirements codified in `UMH-REQ-BASELINE-V1.0`, the feasibility baselines in `UMH-FEASIBILITY-BASELINE-V1.0`, the system architecture in `UMH-ARCH-BASELINE-V1.0`, and the scaffolding baseline `UMH-SCAFFOLD-BASELINE-V1.0`.

Effective immediately upon user approval of this document, **Cryptography Baseline `UMH-CRYPTO-BASELINE-V1.0` is formally LOCKED**. The cryptographic primitives, device identity models, key agreement protocols, pairing challenge engines, Hub-signed enrollment tickets, and tamper-evident audit log structures defined herein serve as the immutable, production-grade foundation for all subsequent identity, networking, VFS storage, and API services.

```
┌────────────────────────────────────────────────────────────────────────────────────────────────┐
│                       UMH CRYPTOGRAPHY BASELINE V1.0 MASTER AUDIT                              │
├────────────────────────────────┬───────────────────────────────┬───────────────────────────────┤
│ Device Identity Keypairs       │ Ed25519 (Sign) + X25519 (ECDH)│ 100% Zeroized Secrets         │
├────────────────────────────────┼───────────────────────────────┼───────────────────────────────┤
│ Human Visual Fingerprints      │ UMH-DEV-XXXX-XXXX-XXXX        │ Constant-Time Verification    │
├────────────────────────────────┼───────────────────────────────┼───────────────────────────────┤
│ Secure Keystore Storage        │ ChaCha20-Poly1305 + Header    │ 0600 POSIX File Permissions   │
├────────────────────────────────┼───────────────────────────────┼───────────────────────────────┤
│ Zero-Trust Pairing Engine      │ 7-Step Async State Machine    │ Role Separation (Client/Node) │
├────────────────────────────────┼───────────────────────────────┼───────────────────────────────┤
│ Short-Code Security Defenses   │ Base32 Unambiguous (8-char)   │ 3-Strike Lockout & 5-min TTL  │
├────────────────────────────────┼───────────────────────────────┼───────────────────────────────┤
│ Enrollment Ticket Protocol     │ Hub-Signed Ed25519 Ticket     │ Forgery & Replay Proof        │
├────────────────────────────────┼───────────────────────────────┼───────────────────────────────┤
│ Cryptographic Audit Logger     │ BLAKE3 Hash Chaining (H0..Hn) │ Rollback & Gap Detection      │
├────────────────────────────────┼───────────────────────────────┼───────────────────────────────┤
│ Standards Compliance (KATs)    │ RFC 8032, RFC 7748, BLAKE3    │ 100% Vector Match Pass        │
├────────────────────────────────┼───────────────────────────────┼───────────────────────────────┤
│ Performance Benchmarks         │ BLAKE3 3.89 GB/s, Ed25519 17µs│ Exceeds All NFR-PERF SLAs     │
├────────────────────────────────┼───────────────────────────────┼───────────────────────────────┤
│ Automated Test Suite           │ 43 Tests (12 unit + 31 integ) │ 100% Pass in scripts/check.ps1│
└────────────────────────────────┴───────────────────────────────┴───────────────────────────────┘
```

---

## 2. Phase 1.2 Subphase Audit & Deliverables Ledger

| Subphase ID | Subphase Title | Governing Deliverables | Primary Outputs & Verified Invariants | Status |
| :--- | :--- | :--- | :--- | :--- |
| **`1.2.1`** | **Device identity keypairs (Ed25519/X25519), keystores & BLAKE3 fingerprints** | [crates/umh-crypto/src/identity.rs](file:///g:/universalMediaHub/crates/umh-crypto/src/identity.rs), [fingerprint.rs](file:///g:/universalMediaHub/crates/umh-crypto/src/fingerprint.rs), [hash.rs](file:///g:/universalMediaHub/crates/umh-crypto/src/hash.rs), [keystore.rs](file:///g:/universalMediaHub/crates/umh-crypto/src/keystore.rs), [tests/crypto_tests.rs](file:///g:/universalMediaHub/crates/umh-crypto/tests/crypto_tests.rs) | Long-term `Ed25519`/`X25519` dual keypair generation, domain-separated seed derivation, memory zeroization (`zeroize::Zeroizing`), human visual fingerprinting (`UMH-DEV-XXXX-XXXX-XXXX`), constant-time fingerprint comparison (`subtle::ConstantTimeEq`), `DeviceKeystore` trait, `MemoryKeystore`, and `EncryptedFileKeystore` (ChaCha20-Poly1305 with magic header `UMH_KEYSTORE_V1\0`, 12-byte random nonce, and `0600` POSIX permissions). 14 automated tests passing. | `COMPLETED` |
| **`1.2.2`** | **Cryptographic pairing protocol engine (QR & short-code handshakes)** | [crates/umh-crypto/src/pairing.rs](file:///g:/universalMediaHub/crates/umh-crypto/src/pairing.rs), [crates/umh-crypto/tests/pairing_tests.rs](file:///g:/universalMediaHub/crates/umh-crypto/tests/pairing_tests.rs) | Zero-trust 7-step pairing handshake state machine (`PairingSessionManager`), 5-minute strict TTL (`PAIRING_CHALLENGE_TTL_SECS = 300`), 8-character base32 short-code generator using unambiguous charset (`23456789ABCDEFGHJKLMNPQRSTUVWXYZ`), 3-attempt lockout defense (`MAX_PAIRING_FAILED_ATTEMPTS = 3`), QR code payload formatting, role binding (`Client` vs `StorageNode` vs `RelayDaemon`), Hub-signed `EnrollmentTicket` with Ed25519 digital signature, and automated expired challenge pruning. 8 integration tests passing. | `COMPLETED` |
| **`1.2.3`** | **Hash-chained cryptographic audit logger (BLAKE3 tamper-evident logs)** | [crates/umh-crypto/src/audit.rs](file:///g:/universalMediaHub/crates/umh-crypto/src/audit.rs), [crates/umh-crypto/tests/audit_tests.rs](file:///g:/universalMediaHub/crates/umh-crypto/tests/audit_tests.rs) | BLAKE3 hash-chained tamper-evident audit logger conforming to `FR-IAM-010` and `FR-ADM-001`. Data models: `AuditActor`, `AuditEventType` (25 event classes), `AuditOutcome`, `AuditClientContext`, and `AuditRecord`. Genesis hash binding: $H_0 = \text{BLAKE3}(\text{"UMH-AUDIT-GENESIS-V1:"} \mathbin{\Vert} \text{host\_id})$. Canonical deterministic record serialization. Continuous chain verification detecting payload alteration, row deletion, sequence gaps, reordering, and timestamp rollback. In-memory `AuditChainBuilder` with state resumption. 7 integration tests passing. | `COMPLETED` |
| **`1.2.4`** | **Cryptography & pairing verification suite (KATs, fuzzing & benchmarks)** | [crates/umh-crypto/tests/vector_fuzz_tests.rs](file:///g:/universalMediaHub/crates/umh-crypto/tests/vector_fuzz_tests.rs), [crates/umh-crypto/benches/crypto_bench.rs](file:///g:/universalMediaHub/crates/umh-crypto/benches/crypto_bench.rs) | Known-Answer Tests (RFC 8032 Ed25519, RFC 7748 X25519, BLAKE3 official vectors); boundary and fuzzing suite (short-code normalization, 3-strike lockout, ticket role elevation, visual fingerprint fuzzing, comprehensive audit chain mutation); cryptographic performance benchmark suite validating compliance with `NFR-PERF-001` and `NFR-SEC-002` (BLAKE3 3.89 GB/s throughput, Ed25519 sign 17.12 µs, verify 51.25 µs, DH 50.30 µs). 9 integration tests passing; all SLA gates verified. | `COMPLETED` |
| **`1.2.5`** | **Phase 1.2 cryptography baseline exit sign-off and baseline lock** | [docs/crypto/PHASE_1_2_BASELINE_SIGNOFF.md](file:///g:/universalMediaHub/docs/crypto/PHASE_1_2_BASELINE_SIGNOFF.md) (This document) | Formal review of cryptographic foundation, key management, pairing protocol, audit logging, verification test suite, benchmark SLA verification, exit criteria checklist passing, baseline lock `UMH-CRYPTO-BASELINE-V1.0`, and authorization to transition to Phase 1.3 (Core Storage Studio VFS Foundation). | `DELIVERED & AWAITING_APPROVAL` |

---

## 3. Detailed Verification of Cryptographic Subsystems

### 3.1 Device Identity Keypairs, Fingerprints & Keystores (`Subphase 1.2.1`)
- **Dual Asymmetric Cryptography:**
  - `DeviceIdentityKeypair` couples an `Ed25519` keypair (identity authentication, pairing signatures, enrollment certificates) and an `X25519` keypair (ephemeral Diffie-Hellman key exchange, AEAD session key negotiation).
  - Implements deterministic derivation from a 32-byte master seed via domain-separated BLAKE3:
    $$\text{Ed25519 Seed} = \text{BLAKE3-Derive}(\text{"umh:device:ed25519-signing-key"}, \text{seed})$$
    $$\text{X25519 Secret} = \text{BLAKE3-Derive}(\text{"umh:device:x25519-agreement-secret"}, \text{seed})$$
- **Memory Hygiene & Zeroization:**
  - Private key bytes exported via `export_private_keys()` are wrapped in `zeroize::Zeroizing<[u8; 32]>` containers, guaranteeing memory wiping upon drop to neutralize cold-boot and memory scraping vectors.
- **Visual Device Fingerprinting:**
  - Canonical `device_id`: 64-character lowercase hexadecimal string of the BLAKE3-256 digest of the Ed25519 verifying key.
  - Visual fingerprint: `UMH-DEV-XXXX-XXXX-XXXX` (12 uppercase hex characters extracted from the first 6 bytes of the BLAKE3 digest, partitioned into 3 chunks).
  - Verified in constant time via `verify_visual_fingerprint` using `subtle::ConstantTimeEq` to prevent side-channel timing attacks during enrollment confirmation.
- **Encrypted Keystore Storage:**
  - `EncryptedFileKeystore` encrypts device key material on disk using `ChaCha20-Poly1305` AEAD.
  - File format: Magic header `UMH_KEYSTORE_V1\0` (16 bytes) $\mathbin{\Vert}$ 12-byte CSPRNG nonce $\mathbin{\Vert}$ AEAD ciphertext with Poly1305 authentication tag.
  - On POSIX platforms, files are created with strict `0600` permissions (`Owner Read/Write Only`).

### 3.2 Cryptographic Pairing Protocol Engine (`Subphase 1.2.2`)
- **Zero-Trust Handshake State Machine:**
  - Governed by `PairingSessionManager` managing transitions across `PendingApproval`, `Approved`, `Rejected`, `Expired`, and `MaxAttemptsExceeded`.
  - Enforces strict 5-minute time-to-live (`PAIRING_CHALLENGE_TTL_SECS = 300`) per challenge ([`NFR-SEC-003`](file:///g:/universalMediaHub/docs/REQUIREMENTS.md#L202)).
- **Short-Code Security Architecture:**
  - 8-character base32 short codes formatted as `XXXX-XXXX` generated from unambiguous charset `23456789ABCDEFGHJKLMNPQRSTUVWXYZ` (excluding visually ambiguous glyphs `0`/`O`, `1`/`I`).
  - Supports user-friendly input: case-insensitive, hyphen-agnostic, and whitespace-tolerant normalization.
  - Rate limiting defense: strictly 3 failed verification attempts before automatic, permanent locking into `PairingState::MaxAttemptsExceeded` ([`NFR-SEC-003`](file:///g:/universalMediaHub/docs/REQUIREMENTS.md#L202)).
- **Hub-Signed Enrollment Tickets:**
  - Approved challenges generate an immutable `EnrollmentTicket` signed by the Hub's long-term Ed25519 key over canonical payload:
    $$\text{Payload} = \text{"UMH:TICKET:v1:"} \mathbin{\Vert} \text{device\_id} \mathbin{\Vert} \text{signing\_pub} \mathbin{\Vert} \text{agreement\_pub} \mathbin{\Vert} \text{hub\_id} \mathbin{\Vert} \text{account\_id} \mathbin{\Vert} \text{role} \mathbin{\Vert} \text{roots} \mathbin{\Vert} \text{timestamp}$$
  - Prevents role elevation (`Client` $\rightarrow$ `StorageNode`) and unauthorized account binding.
  - Custom Serde serialization formats 64-byte Ed25519 signatures as clean hexadecimal strings.

### 3.3 Hash-Chained Cryptographic Audit Logger (`Subphase 1.2.3`)
- **Tamper-Evident Chaining Mathematics:**
  - Conforms strictly to [`FR-IAM-010`](file:///g:/universalMediaHub/docs/REQUIREMENTS.md#L59) and [`FR-ADM-001`](file:///g:/universalMediaHub/docs/REQUIREMENTS.md#L141).
  - Genesis Hash:
    $$H_0 = \text{BLAKE3}(\text{"UMH-AUDIT-GENESIS-V1:"} \mathbin{\Vert} \text{host\_id})$$
  - Deterministic Canonical Record Encoding:
    $$\text{Payload}_n = \text{"UMH-AUDIT-RECORD-V1:"} \mathbin{\Vert} \text{seq} \mathbin{\Vert} \text{ts\_ms} \mathbin{\Vert} \text{actor} \mathbin{\Vert} \text{event} \mathbin{\Vert} \text{urn} \mathbin{\Vert} \text{ctx} \mathbin{\Vert} \text{outcome} \mathbin{\Vert} \text{details}$$
  - Entry Hash:
    $$H_n = \text{BLAKE3}(H_{n-1} \mathbin{\Vert} \text{Payload}_n)$$
- **Comprehensive Audit Event Taxonomy:**
  - 25 strongly typed event variants covering Authentication (`AuthLoginSuccess`, `AuthLoginFailure`, `AuthLogout`, `AuthMfaChallenge`, `AuthRateLimited`), Pairing (`DevicePairingInitiated`, `DevicePairingConfirmed`, `DevicePairingRejected`, `DeviceRevoked`), RBAC Administration (`UserCreated`, `UserDeleted`, `UserRoleModified`), Storage Lifecycle (`StorageRootEnrolled`, `StorageRootModified`, `StorageRootUnmounted`), File Mutations (`FileCreated`, `FileModified`, `FileDeleted`, `FileRenamedMoved`), Sharing (`ShareTokenCreated`, `ShareTokenAccessed`, `ShareTokenRevoked`), and Security Operations (`KeystoreRotated`).
- **Chain Verification Engine:**
  - `verify_audit_chain(host_id, records)` validates monotonic sequences ($S_n = S_{n-1} + 1$), hash links ($P_n = H_{n-1}$), canonical entry hashes, and monotonic non-decreasing timestamps ($T_n \ge T_{n-1}$).
  - Detects single-bit payload alteration, row deletion, record insertion, record swapping, and timestamp rollback.

### 3.4 Verification Suite: KATs, Fuzzing & Performance Benchmarks (`Subphase 1.2.4`)
- **Known-Answer Test (KAT) Conformance:**
  - Verified RFC 8032 Ed25519 vectors across empty, 1-byte, and 2-byte messages.
  - Verified RFC 7748 X25519 Curve25519 Diffie-Hellman vectors between Alice and Bob.
  - Verified BLAKE3 official test vectors (empty, 1-byte, 3-byte, keyed hash, key derivation).
- **Fuzzing & Adversarial Testing:**
  - Fuzzed short-code inputs with malformed lengths, forbidden symbols, and injection strings.
  - Fuzzed 3-strike lockout and TTL boundaries.
  - Fuzzed enrollment ticket role elevation, account ID tampering, root expansion, and signature bit-flips.
  - Fuzzed every field across hash-chained audit log entries.
- **Cryptographic SLA Benchmark Verification:**

```
==========================================================================================
 Universal Media Hub (UMH) — Cryptographic Benchmark Suite Results
 Conformance verification for NFR-PERF-001, NFR-SEC-002 (Release Profile)
==========================================================================================
| Cryptographic Primitive / Operation        |    Iters | Mean Latency | Throughput |
|--------------------------------------------|----------|-------------|------------|
| BLAKE3 Hash (64 Bytes)                     |    50000 |    50.86 ns |     1.17 GB/s |
| BLAKE3 Hash (64 KB)                        |     5000 |    28.00 µs |     2.18 GB/s |
| BLAKE3 Hash (1 MB)                         |      500 |   250.84 µs |     3.89 GB/s |
| Ed25519 Keypair Generation                 |     2000 |    16.47 µs |      N/A   |
| Ed25519 Sign (256 B Payload)               |    10000 |    17.12 µs |    14.26 MB/s |
| Ed25519 Verify (256 B Payload)             |    10000 |    51.25 µs |     4.76 MB/s |
| X25519 Diffie-Hellman Key Exchange         |     5000 |    50.30 µs |      N/A   |
| ChaCha20-Poly1305 Encrypt (64 KB)          |     2000 |    44.40 µs |     1.37 GB/s |
| ChaCha20-Poly1305 Decrypt (64 KB)          |     2000 |    41.86 µs |     1.46 GB/s |
| Audit Chain Append (1 Record)              |    10000 |     1.27 µs |      N/A   |
| Audit Chain Verify (1,000 Records)         |      500 |   991.64 µs |      N/A   |
==========================================================================================
[PASS] All cryptographic primitives satisfy UMH performance and latency SLA gates.
```

---

## 4. Phase 1.2 Exit Criteria Verification Checklist

```
==================================================================================================
              PHASE 1.2: CORE CRYPTOGRAPHY & SECURE PAIRING ENGINE — EXIT CRITERIA AUDIT
==================================================================================================
 [X] CRIT-1.2-01: Dual Ed25519/X25519 keypair generation, domain-separated seed derivation, and
                  memory zeroization implemented in crates/umh-crypto.
                  VERIFIED: Tested in crates/umh-crypto/tests/crypto_tests.rs; 100% passing.

 [X] CRIT-1.2-02: Human visual fingerprint generator and constant-time comparison (UMH-DEV-*)
                  conforming to FR-IAM-005 and NFR-SEC-002.
                  VERIFIED: Tested in crates/umh-crypto/tests/vector_fuzz_tests.rs; 100% passing.

 [X] CRIT-1.2-03: Encrypted file keystore (ChaCha20-Poly1305 AEAD) with magic header, random nonce,
                  and 0600 POSIX file permissions implemented and verified.
                  VERIFIED: Tested in crates/umh-crypto/tests/crypto_tests.rs; 100% passing.

 [X] CRIT-1.2-04: Pairing protocol state machine supporting QR payload and short-code handshakes
                  with strict 5-minute TTL (NFR-SEC-003) and 3-strike lockout defense.
                  VERIFIED: Tested in crates/umh-crypto/tests/pairing_tests.rs; 100% passing.

 [X] CRIT-1.2-05: Hub-signed Ed25519 enrollment tickets bound to device public keys and authorized
                  roles (Client vs StorageNode vs RelayDaemon) preventing forgery and role elevation.
                  VERIFIED: Tested in crates/umh-crypto/tests/pairing_tests.rs; 100% passing.

 [X] CRIT-1.2-06: BLAKE3 hash-chained tamper-evident audit logger conforming to FR-IAM-010 and
                  FR-ADM-001 with deterministic canonical serialization and genesis binding.
                  VERIFIED: Tested in crates/umh-crypto/tests/audit_tests.rs; 100% passing.

 [X] CRIT-1.2-07: Audit chain verification engine detecting payload alteration, row deletion,
                  sequence gaps, reordering, and timestamp rollback.
                  VERIFIED: Tested in crates/umh-crypto/tests/vector_fuzz_tests.rs; 100% passing.

 [X] CRIT-1.2-08: Known-Answer Tests (KATs) passing against RFC 8032 (Ed25519), RFC 7748 (X25519),
                  and official BLAKE3 test vectors.
                  VERIFIED: Tested in crates/umh-crypto/tests/vector_fuzz_tests.rs; 100% passing.

 [X] CRIT-1.2-09: Cryptographic performance benchmarks meeting or exceeding all NFR SLAs
                  (BLAKE3 >= 100 MB/s, Ed25519 sign < 1000 µs, verify < 2000 µs, DH < 2000 µs).
                  VERIFIED: Tested via cargo bench in crates/umh-crypto/benches/crypto_bench.rs.

 [X] CRIT-1.2-10: Automated workspace verification passes all 4 quality gates (cargo fmt,
                  cargo clippy -D warnings, cargo test, cargo deny) with zero warnings or errors.
                  VERIFIED: Verified via scripts/check.ps1 in 6.15s; 43 tests passing.
==================================================================================================
 OVERALL PHASE 1.2 AUDIT RESULT: ALL 10 EXIT CRITERIA SATISFIED (100% PASS RATE)
 BASELINE LOCK STATUS: UMH-CRYPTO-BASELINE-V1.0 IS LOCKED
==================================================================================================
```

---

## 5. Formal Baseline Lock & Sign-Off Authorization

With all 10 exit criteria audited and verified, **Phase 1.2 is 100% COMPLETE**.

### Baseline Invariants Sealed:
1. **Zero-Trust Device Identity:** Every device in the UMH topology MUST hold an Ed25519/X25519 keypair. All authentication handshakes MUST be cryptographically proven via digital signatures.
2. **Deterministic Hashing Standard:** All content hashing, deduplication checksums, audit chaining, and subkey derivations MUST use BLAKE3.
3. **Short-Code Security Envelope:** Short codes MUST use unambiguous base32, MUST expire within 300 seconds, and MUST lock permanently upon 3 failed attempts.
4. **Tamper-Evident Auditability:** All security, authentication, RBAC, storage root, and file mutation events MUST be recorded in the BLAKE3 hash chain.

### Authorization to Advance:
Upon user approval of this sign-off document:
1. Baseline **`UMH-CRYPTO-BASELINE-V1.0`** is formally locked and immutable.
2. Phase 1.2 is marked **`COMPLETED`** in project tracking.
3. Execution authorization is granted to proceed to **Phase 1.3: Core Storage Studio VFS Foundation** (`Subphase 1.3.1: Canonical Virtual File System Trait Abstraction & Metadata Models`).

---
*Universal Media Hub Engineering Directorate — Confidential & Proprietary*
