# Universal Media Hub (UMH) — Identity, Cryptographic Pairing & RBAC Architecture
**Document ID:** `UMH-DOC-0.3.4`  
**Stage / Phase / Subphase:** Stage 0 (Discovery and Foundation) → Phase 0.3 (System Architecture & Design) → **Subphase 0.3.4**  
**Status:** `COMPLETED` (Approved by User 2026-11-29)  
**Lead Authors:** Security Engineer, Rust Backend Lead & Principal Architect  
**Effective Date:** 2026-11-29  

---

## 1. Executive Summary & Security Philosophy

This document defines the comprehensive architecture for **Identity Management, Device Cryptography, Zero-Trust Pairing, Two-Tier RBAC, and Tamper-Evident Audit Logging** within Universal Media Hub (UMH).

The UMH security architecture is built upon five foundational tenets:
1. **Zero-Cloud Autonomy:** All identity lifecycles, authentication flows, and permission grants are managed entirely on the Primary Hub without third-party identity providers or external dependencies.
2. **Zero Default Credentials:** No hardcoded admin usernames, default passwords, or backdoor credentials exist. Bootstrap initialization is protected by an ephemeral single-use 256-bit token.
3. **Cryptographic Device Identity:** Devices are identified not by spoofable IP/MAC addresses or bearer cookies, but by hardware-secured `Ed25519` cryptographic keypairs.
4. **Two-Tier RBAC Intersection Engine:** Permissions are evaluated through a deny-by-default intersection of Account Roles, Storage Root Grants, and Profile Policies, subject to physical read-only hardware ceilings.
5. **Cryptographic Tamper-Evident Audit Chain:** All security, authentication, and file mutation events are recorded in an append-only BLAKE3 hash-linked ledger.

---

## 2. Self-Hosted Identity Lifecycle & Zero-Cloud Bootstrap (`FR-IAM-001`, `FR-IAM-002`, `FR-IAM-003`)

```
   ┌────────────────────────────────────────────────────────┐
   │ 1. First-Run Service Boot (services/host)              │
   │    Generates 256-bit Random Token                      │
   │    Writes to /var/lib/umh/bootstrap_token.txt (0600)   │
   └───────────────────────────┬────────────────────────────┘
                               │
                               ▼
   ┌────────────────────────────────────────────────────────┐
   │ 2. Admin Initialization Flow (apps/web or CLI)         │
   │    Admin enters bootstrap token from local server file │
   │    Establishes Primary SuperAdmin Account              │
   │    Configures Argon2id Password + Enforces TOTP MFA   │
   └───────────────────────────┬────────────────────────────┘
                               │
                               ▼
   ┌────────────────────────────────────────────────────────┐
   │ 3. Bootstrap Token Invalidation                        │
   │    Token file deleted; bootstrap endpoint disabled     │
   │    Full cryptographic audit log entry created          │
   └────────────────────────────────────────────────────────┘
```

### 2.1 First-Run Bootstrap Token Protocol (`FR-IAM-001`)
- **Token Generation:** On initial startup with an uninitialized database, `services/host` generates a 256-bit cryptographically secure random token (`umh-boot-[32-hex]`).
- **File Security:** The token is written to `%LOCALAPPDATA%\UniversalMediaHub\bootstrap_token.txt` (Windows) or `/var/lib/umh/bootstrap_token.txt` (Linux/macOS) with strict `0600` (`rw-------`) permissions.
- **Consumption:** The first-run web wizard requires pasting this token to create the SuperAdmin account. Upon submission, the token is permanently invalidated in memory and deleted from disk.

### 2.2 Account vs. Profile Domain Model (`FR-IAM-002`)
UMH separates the **Security Identity (Account)** from the **Personalization Persona (Profile)**:

```
┌──────────────────────────────────────────────────────────────────────────────┐
│                              Account Domain Model                            │
│  - account_id (UUID v4)                                                      │
│  - username / email                                                          │
│  - password_hash (Argon2id: m=19456, t=2, p=1)                               │
│  - totp_secret (RFC 6238 encrypted with AEAD)                                │
│  - recovery_codes (10 single-use Argon2id hashes)                            │
│  - global_role (SuperAdmin, HostAdmin, StandardUser, GuestUser)             │
│  - registered_devices (Set of Ed25519 public keys)                           │
└──────────────────────────────────────┬───────────────────────────────────────┘
                                       │ 1:N Relationship
        ┌──────────────────────────────┴──────────────────────────────┐
        ▼                                                             ▼
┌─────────────────────────────────────────┐   ┌─────────────────────────────────────────┐
│        Profile A: Maya (Parent)         │   │         Profile B: Sam (Kid)            │
│ - profile_id: prof-maya-01              │   │ - profile_id: prof-sam-02               │
│ - pin_hash: Optional Argon2id PIN       │   │ - pin_hash: Argon2id("1234")            │
│ - content_rating_ceiling: R / TV-MA     │   │ - content_rating_ceiling: PG / TV-Y7    │
│ - watch_history & preferences           │   │ - watch_history & preferences           │
└─────────────────────────────────────────┘   └─────────────────────────────────────────┘
```

### 2.3 Password Hashing & MFA Recovery (`FR-IAM-003`, `NFR-SEC-002`)
- **Argon2id Parameters:** Memory `m = 19,456 KiB` (19 MB), iterations `t = 2`, parallelism `p = 1`, salt length = 16 bytes. Complies with OWASP and RFC 9106 password hashing baselines.
- **RFC 6238 TOTP MFA:** Standard 30-second timestep, 6-digit codes using SHA-1/SHA-256 HMAC. TOTP secrets are stored in the database encrypted at rest with `ChaCha20-Poly1305` AEAD.
- **Emergency Recovery:** 10 single-use alphanumeric recovery codes generated during MFA setup.
- **Offline CLI Admin Recovery:** If all admin credentials/MFA devices are lost, physical access to the host allows emergency recovery:
  ```bash
  umh-host-service --reset-admin-password --user alex
  ```

---

## 3. Cryptographic Device Identity & Zero-Trust Pairing (`FR-IAM-004`, `FR-IAM-005`)

```
   [Unpaired Client Device (apps/mobile)]              [Primary Hub (services/host)]            [Paired Admin Device (apps/web)]
                    │                                                │                                         │
                    │ 1. POST /api/v1/pairing/init ─────────────────►│                                         │
                    │    (Sends Ephemeral X25519 PubKey)             │                                         │
                    │                                                │                                         │
                    │◄── 2. Returns ChallengeId & ShortCode ─────────┤                                         │
                    │    (Displays QR & ShortCode, TTL <= 5 min)     │                                         │
                    │                                                │                                         │
                    │                                                │◄── 3. Admin Scans QR / Enters ShortCode ┤
                    │                                                │    (Authenticates with Admin Session)   │
                    │                                                │                                         │
                    │                                                ├──── 4. Displays Device Visual Hash ────►│
                    │                                                │    ("UMH-DEV-A9B2-4C1F-88E0")           │
                    │                                                │                                         │
                    │                                                │◄── 5. Admin Approves & Confirms Role ───┤
                    │                                                │    (Specifies Client vs Storage Node)   │
                    │                                                │                                         │
                    │◄── 6. Issues Permanent Device Certificate ─────┤                                         │
                    │    (Signed by Hub Ed25519 Private Key)         │                                         │
                    │                                                │                                         │
                    │ 7. Stores Keys in Platform Keystore            │                                         │
                    │    Subsequent Handshakes use Ed25519 Challenge │                                         │
```

### 3.1 Device Identity & Platform Keystores (`FR-IAM-004`)
- Every client and storage node generates a long-term **`Ed25519` keypair** for identity and digital signatures, and an **`X25519` keypair** for key exchange.
- Private keys are protected using platform-native hardware security:
  - **Windows:** DPAPI (`CryptProtectData`) / TPM via Windows Credential Guard.
  - **macOS / iOS:** Apple Keychain Services (`kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly`).
  - **Android:** Android Keystore Provider (hardware-backed StrongBox / TEE).
  - **Linux:** FreeDesktop Secret Service API (`org.freedesktop.secrets`).

### 3.2 Visual Device Fingerprint (`FR-IAM-004`)
To prevent Machine-In-The-Middle (MITM) attacks during pairing, devices display a human-verifiable visual hash:

$$\text{Device Fingerprint} = \texttt{"UMH-DEV-"}\mathbin{\Vert}\text{BLAKE3}(\text{Device\_Public\_Key})[0..8] \text{ (Hex formatted)}$$
Example: `UMH-DEV-A9B2-4C1F-88E0`

### 3.3 7-Step Zero-Trust Pairing Protocol (`FR-IAM-005`)
1. **Challenge Allocation:** Unpaired client initiates pairing; Hub creates pairing session with `TTL = 300s` (5 minutes).
2. **Display:** Client renders QR code encoding `{ hub_id, session_id, ephemeral_pubkey, fingerprint }` and an 8-character alphanumeric short-code.
3. **Admin Scan:** Authenticated Admin device scans QR or enters short-code.
4. **Visual Verification:** Both screens display the visual fingerprint for side-by-side human confirmation.
5. **Role Assignment:** Admin explicitly designates device role (`Client Device` vs `Storage Host Node`). Enrolling a Storage Host Node strictly requires the `SuperAdmin` role.
6. **Certificate Issuance:** Primary Hub signs a device enrollment certificate bound to the client's `Ed25519` public key.
7. **Lockout Protection:** Max 3 failed attempts per pairing challenge before instant invalidation.

---

## 4. Granular Two-Tier RBAC & Permission Engine (`FR-IAM-006`, `FR-IAM-007`)

### 4.1 The Two-Tier Intersection Model
Security permissions are evaluated dynamically across three intersecting dimensions:

$$\text{Effective Action Allowed} = (\text{Account Role} \cap \text{Storage Root Grant} \cap \text{Profile Policy}) \le \text{Hardware Root Ceiling}$$

```
                                  [Incoming Request]
                                          │
                                          ▼
                      ┌───────────────────────────────────────┐
                      │ Tier 1: Global Account Role Check     │
                      │ SuperAdmin, HostAdmin, Standard, Guest│
                      └───────────────────┬───────────────────┘
                                          │
                                          ▼
                      ┌───────────────────────────────────────┐
                      │ Tier 2: Per-Storage-Root Grant Check  │
                      │ ReadOnly, ReadWrite, Administer       │
                      └───────────────────┬───────────────────┘
                                          │
                                          ▼
                      ┌───────────────────────────────────────┐
                      │ Tier 3: Profile Policy Filter         │
                      │ Content Rating Ceiling (PG-13, R)     │
                      └───────────────────┬───────────────────┘
                                          │
                                          ▼
                      ┌───────────────────────────────────────┐
                      │ Physical Storage Root Hardware Ceiling│
                      │ Read-Only Disk Mounts CAPPED at READ  │
                      └───────────────────┬───────────────────┘
                                          │
                               ┌──────────┴──────────┐
                               ▼ Pass                ▼ Fail
                         ┌───────────┐         ┌───────────┐
                         │  EXECUTE  │         │  DENY 403 │
                         └───────────┘         └───────────┘
```

### 4.2 Role Matrix & Permitted Actions (`FR-IAM-006`)
| Role Name | User Management | Storage Root Management | Media Streaming | File Upload / Mutation | External Share Creation |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **`SuperAdmin`** | Full (CRUD, MFA reset) | Full (Add, Remove, Re-index) | Full (All ratings) | Full (Write roots) | Yes (All roots) |
| **`HostAdmin`** | View Users | Manage Assigned Roots Only | Full (All ratings) | Write Assigned Roots | Yes (Assigned roots) |
| **`StandardUser`**| Edit Own Profile | None | Filtered by Profile Rating | Write Granted Roots | Yes (If permitted) |
| **`GuestUser`** | None | None | LAN Media Streaming Only | None (Read-only) | No |
| **`ShareRecipient`**| None | None | Single shared item/folder | None (or upload box only)| No |

### 4.3 Physical Root Ceiling Invariant
- **Rule:** If a storage root is mounted on read-only physical media (e.g., write-locked SD card, read-only SMB/NFS share, or OS filesystem mount flag `MS_RDONLY` / `FILE_READ_ONLY_VOLUME`), **the permission engine caps effective permissions at `ReadOnly`**.
- Even a `SuperAdmin` cannot execute write, delete, or upload operations against a physically read-only root.

---

## 5. Session Management, Signed URLs & Instant Revocation (`FR-IAM-008`, `FR-IAM-009`)

```
   [Client Device]                                              [Primary Hub (services/host)]
          │                                                                   │
          │ 1. Authenticate with Device Ed25519 Signature ───────────────────►│
          │                                                                   │
          │◄── 2. Returns Device-Bound Refresh Token + Short-Lived Access ────┤
          │    (Access Token TTL <= 15 min; Refresh Token bound to PubKey)    │
          │                                                                   │
          │ 3. GET /api/v1/media/:id/playback-ticket ────────────────────────►│
          │                                                                   │
          │◄── 4. Issues Single-Use Signed Stream URL ────────────────────────┤
          │    (HMAC-BLAKE3 Signature, TTL <= 1 hour)                         │
          │                                                                   │
          │ 5. GET /stream?token={sig}&exp={ts}&profile={id} ────────────────►│
          │                                                                   │
          │ ═══════════════════════════ REVOCATION EVENT ════════════════════ │
          │ Admin revokes device / profile via UI or CLI                      │
          │                                                                   │
          │                                                                   ├──► A. Add Token to Memory Bloom Filter
          │                                                                   ├──► B. Terminate Client WebSocket
          │                                                                   ├──► C. Kill Active FFmpeg Transcode Guard
          │                                                                   └──► D. Reject Signed Stream URL (< 2.0s)
```

### 5.1 Device-Bound Dual-Token Model (`FR-IAM-008`)
1. **Access Token:** Short-lived JWT/Paseto token (`TTL = 15 minutes`). Used for high-frequency REST API calls.
2. **Refresh Token:** Long-lived rotating token (`TTL = 30 days`). Bound to the client's `Ed25519` public key. To refresh an access token, the client must cryptographically sign a server-issued challenge nonce using its private key, preventing stolen refresh tokens from functioning on other devices.

### 5.2 Scoped Signed Streaming URLs
- Media streaming requires fast, direct HTTP 206 chunk fetching without repetitive authorization overhead on every video segment.
- UMH generates single-item scoped signed URLs with a strict **`TTL ≤ 1 hour`**:
  $$\text{URL} = \texttt{/api/v1/media/stream?media\_id=...&exp=...&sub=...&sig=} \text{BLAKE3-MAC}(K_{\text{stream}}, \text{payload})$$
- The URL is cryptographically valid only for that specific media item, profile, and expiration timestamp.

### 5.3 Instant Revocation Engine (`FR-IAM-009`, `NFR-REL-003`)
When an administrator revokes a device or user account, UMH guarantees full propagation in **`≤ 2.0 seconds`**:
1. **In-Memory Revocation List:** The revoked token hash is added to a high-speed lock-free Bloom filter and SQLite `revoked_tokens` table.
2. **WebSocket Eviction:** Active WebSocket subscriptions for the revoked session are immediately severed with close code `4401 (Session Revoked)`.
3. **Transcode Termination:** Any running FFmpeg child process tied to the session is instantly reaped via `TranscodeProcessGuard::kill()`.
4. **Signed URL Rejection:** Subsequent segment requests using URLs signed under the revoked session are rejected with HTTP 403.

---

## 6. Tamper-Evident BLAKE3 Hash-Chained Audit Logging (`FR-IAM-010`)

Every critical authentication, authorization, storage mutation, and sharing action is recorded in an immutable, cryptographically verifiable hash chain.

```
┌────────────────────────┐      ┌────────────────────────┐      ┌────────────────────────┐
│     Audit Block n-1    │      │      Audit Block n     │      │     Audit Block n+1    │
├────────────────────────┤      ├────────────────────────┤      ├────────────────────────┤
│ - sequence: 1024       │      │ - sequence: 1025       │      │ - sequence: 1026       │
│ - prev_hash: e3b0c4... ├─────►│ - prev_hash: a7f8b9... ├─────►│ - prev_hash: c1d2e3... │
│ - event: AUTH_LOGIN    │      │ - event: FILE_DELETE   │      │ - event: SHARE_CREATE  │
│ - entry_hash: a7f8b9...│      │ - entry_hash: c1d2e3...│      │ - entry_hash: 9f8e7d...│
└────────────────────────┘      └────────────────────────┘      └────────────────────────┘
```

### 6.1 Cryptographic Chain Formula
$$\text{entry\_hash}_n = \text{BLAKE3}(\text{entry\_hash}_{n-1} \mathbin{\Vert} \text{canonical\_record\_bytes}_n)$$

- **Genesis Block:** Initialized during first-run bootstrap with `BLAKE3(installation_salt || "UMH-AUDIT-GENESIS-V1")`.
- **Canonical Serialization:** Audit entries are serialized to canonical deterministic CBOR (RFC 8949) before hashing, eliminating whitespace or encoding ambiguity.

### 6.2 Mandatory Audit Event Classes
| Event Class | Covered Security Actions |
| :--- | :--- |
| **`AUTH_*`** | Login success/failure, MFA verification, logout, password change, recovery code usage. |
| **`DEVICE_*`** | Pairing initiated, pairing approved/rejected, device enrolled, device revoked. |
| **`RBAC_*`** | Role modified, storage root grant changed, profile rating ceiling altered. |
| **`STORAGE_*`** | Storage root added, removed, hot-plug detected, degraded, integrity error. |
| **`FILE_MUTATION_*`** | File committed, deleted, version restored, archive extracted. |
| **`SHARE_*`** | Internal share created, expiring external link generated, share revoked, password failed. |

### 6.3 Audit Integrity Verification API
- The Admin Console provides a one-click **"Verify Audit Chain"** tool.
- The verification task replays the BLAKE3 hash chain from genesis to the latest record in SQLite.
- If any row was modified, inserted, or deleted directly in SQLite by a malicious actor, the verification halts and reports the exact sequence number where the hash chain broke.

---

## 7. Requirement Traceability Matrix

| Requirement ID | Requirement Scope | Evaluated Architecture Section | Verification Verdict |
| :--- | :--- | :--- | :--- |
| **`FR-IAM-001`** | Self-Hosted Identity Lifecycle & Zero-Cloud Bootstrap | Section 2.1 | **VERIFIED** — 256-bit bootstrap token in 0600 file. |
| **`FR-IAM-002`** | Account vs Profile Separation | Section 2.2 | **VERIFIED** — Account/Profile relational model. |
| **`FR-IAM-003`** | Multi-Factor Authentication & Recovery | Section 2.3 | **VERIFIED** — RFC 6238 TOTP + 10 recovery codes. |
| **`FR-IAM-004`** | Cryptographic Device Identity & Ed25519 Keys | Sections 3.1, 3.2 | **VERIFIED** — Ed25519 in OS keystores + visual fingerprints. |
| **`FR-IAM-005`** | Zero-Trust Device Pairing Protocol | Section 3.3 | **VERIFIED** — 7-step QR protocol with TTL <= 5 min. |
| **`FR-IAM-006`** | Granular Two-Tier RBAC Permission Engine | Sections 4.1, 4.2 | **VERIFIED** — Intersection model (Role $\cap$ Root $\cap$ Profile). |
| **`FR-IAM-007`** | Per-Storage-Root Permission Grants & Hardware Ceiling | Sections 4.2, 4.3 | **VERIFIED** — Physical read-only hardware ceiling enforced. |
| **`FR-IAM-008`** | Session Management & Rotating Device-Bound Tokens | Sections 5.1, 5.2 | **VERIFIED** — Ed25519-bound refresh tokens + signed URLs. |
| **`FR-IAM-009`** | Instant Revocation & Active Session Eviction | Section 5.3 | **VERIFIED** — <= 2.0s propagation with process termination. |
| **`FR-IAM-010`** | Tamper-Evident BLAKE3 Hash-Chained Audit Logging | Sections 6.1, 6.2 | **VERIFIED** — Append-only CBOR hash chain with verification. |
| **`NFR-SEC-002`** | Cryptographic Baseline & Algorithm Bounds | Sections 2.3, 3.1 | **VERIFIED** — Argon2id, Ed25519, X25519, ChaCha20-Poly1305. |
| **`NFR-SEC-003`** | Session Token & Signed URL TTLs | Sections 5.1, 5.2 | **VERIFIED** — Access token <=15m; signed URL <=1h. |

---

## 8. Conclusion & Subphase 0.3.4 Sign-Off Recommendation

The architectural design of Identity Management, Cryptographic Device Pairing, Two-Tier RBAC, and Tamper-Evident Audit Logging guarantees zero-cloud autonomy, zero default credentials, unforgeable hardware-bound device identities, and immutable security auditing.

The Lead Security Engineer and Rust Backend Lead recommend formal sign-off and approval of Subphase `0.3.4`.
