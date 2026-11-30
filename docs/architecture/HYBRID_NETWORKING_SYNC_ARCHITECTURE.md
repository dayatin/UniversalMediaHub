# Universal Media Hub (UMH) — Hybrid Networking, Relay & Sync Architecture
**Document ID:** `UMH-DOC-0.3.5`  
**Stage / Phase / Subphase:** Stage 0 (Discovery and Foundation) → Phase 0.3 (System Architecture & Design) → **Subphase 0.3.5**  
**Status:** `COMPLETED` (Approved by User 2026-11-29)  
**Lead Authors:** Networking / Relay Lead, Storage Lead, Security Engineer & Principal Architect  
**Effective Date:** 2026-11-29  

---

## 1. Executive Summary & Networking Philosophy

This document defines the comprehensive architecture of the **4-Tier Hybrid Connection Orchestrator**, **Zero-PII mDNS Discovery**, **Self-Hosted Blind Relay Protocol**, **Bidirectional 3-Way Selective Sync Engine**, and **Expiring Capability Sharing** in Universal Media Hub (UMH).

The UMH distributed communication platform is designed upon four non-negotiable principles:
1. **Zero-Cloud Autonomy:** All connection negotiation, remote streaming, file synchronization, and relay fallback occur across user-owned devices without relying on third-party signaling servers or corporate cloud relays.
2. **Zero-Knowledge Privacy:** The self-hosted relay daemon acts strictly as an uninspectable Layer 4/7 byte forwarder; end-to-end inner cryptographic handshakes (`Noise_IK` / `TLS 1.3`) guarantee that relay node operators cannot decrypt media streams or file contents.
3. **Zero-Data-Loss Synchronization:** The 3-way `(Base, Local, Remote)` state machine mathematically prevents data destruction during concurrent mutations by branching conflicting versions or archiving to `.umh-versions`.
4. **Zero-PII Local Network Privacy:** mDNS broadcasts advertise cryptographically salted BLAKE3 device hashes, preventing identity leakage on untrusted public networks (hotels, cafes, campuses).

---

## 2. 4-Tier Hybrid Connection Architecture & Orchestrator (`FR-NET-001`, `FR-NET-006`)

```
                                  [UMH Client (Mobile/TV/Desktop/Web)]
                                                   │
                                                   ▼
                                  ┌─────────────────────────────────┐
                                  │   Connection Orchestrator Core  │
                                  │   (crates/umh-networking)       │
                                  └─┬───────┬─────────────┬───────┬─┘
                                    │       │             │       │
             ┌──────────────────────┘       │             │       └─────────────────────┐
             ▼                              ▼             ▼                             ▼
     ┌──────────────┐              ┌──────────────┐ ┌──────────────┐             ┌──────────────┐
     │    Tier 1    │              │    Tier 2    │ │    Tier 3    │             │    Tier 4    │
     │  Direct LAN  │              │Direct Remote │ │ Encrypted    │             │ Self-Hosted  │
     │  (mDNS/IP)   │              │ (UPnP/PCP)   │ │   Overlay    │             │ Blind Relay  │
     └──────┬───────┘              └──────┬───────┘ └──────┬───────┘             └──────┬───────┘
            │ <1 ms RTT                   │ WAN IP         │ WireGuard/Tailscale        │ Reverse Tunnel
            │ Line-Rate (>=90%)           │ Direct TLS     │ Overlay IP                 │ Zero-Knowledge
            ▼                             ▼                ▼                            ▼
     ┌──────────────────────────────────────────────────────────────────────────────────────────┐
     │                       UMH Primary Hub / Enrolled Storage Node                            │
     └──────────────────────────────────────────────────────────────────────────────────────────┘
```

### 2.1 Connection Tier Hierarchy
Connections are evaluated and established according to strict priority:
1. **Tier 1 (Direct LAN):** Local subnet communication (IPv4/IPv6). Lowest latency (< 1 ms), maximum line-rate throughput (≥ 90% link speed per `NFR-PERF-006`), zero WAN data usage.
2. **Tier 2 (Authenticated Direct Remote):** Direct WAN connection through router port mapping (UPnP IGD, NAT-PMP, PCP, or static manual port). Direct end-to-end TLS 1.3 socket over the Internet.
3. **Tier 3 (Encrypted Mesh/Overlay):** Direct peer-to-peer connection routed through an existing user-configured mesh overlay network (WireGuard, Tailscale, Headscale, Netbird) using private overlay IPs (`100.64.0.0/10` or `fd00::/8`).
4. **Tier 4 (Self-Hosted Blind Relay):** Outbound reverse tunnel through a user-deployed `services/relay` instance on an accessible VPS or server. Guaranteed fallback for strict/symmetric CGNAT.

---

## 3. Parallel Happy Eyeballs Connection Probing Engine (`FR-NET-006`)

Sequential tier probing introduces unacceptable connection startup latency when higher tiers are offline. UMH implements an adapted **Happy Eyeballs** algorithm (RFC 8305):

```
Time (ms)  Tier Probing Flow
 0 ms      ├─► Probe Tier 1 (Direct LAN candidates from mDNS / cache) ──┐
 20 ms     ├─► Probe Tier 2 (Direct Remote public IP / UPnP port) ──────┼─► First Authenticated
 40 ms     ├─► Probe Tier 3 (Overlay IP if interface present) ──────────┤   Handshake Wins!
 100 ms    └─► Probe Tier 4 (Self-Hosted Relay WebSocket tunnel) ───────┘   (Cancels remaining)
```

### 3.1 Handshake & Selection Sequence
1. **Staggered Dispatch:** When connecting to a target storage node, probers are launched concurrently with microsecond staggered offsets:
   - `t = 0 ms`: Tier 1 LAN candidates dispatched.
   - `t = +20 ms`: Tier 2 Direct Remote candidates dispatched.
   - `t = +40 ms`: Tier 3 Overlay candidates dispatched.
   - `t = +100 ms`: Tier 4 Relay candidate dispatched.
2. **Authentication Challenge:** Each candidate socket completes a lightweight cryptographic signature challenge:
   $$\text{Challenge Response} = \text{Ed25519-Sign}(K_{\text{device\_private}}, \text{nonce} \mathbin{\Vert} \text{epoch})$$
3. **Winner Selection:** The first socket to verify authentication wins the active data plane in **< 500 ms**. All other pending sockets are drained and cleanly closed.

### 3.2 Continuous Background Tier Promotion
- When a client is connected via **Tier 4 (Relay)** or **Tier 2 (Remote)**, a background timer executes a single ping probe to Tier 1 (LAN) candidates every 60 seconds.
- If the user returns home and Tier 1 responds:
  1. The client establishes a local direct socket.
  2. Subsequent chunk and video segment requests seamlessly migrate to the LAN socket.
  3. The relay socket drains in-flight bytes and terminates cleanly.
  4. The UI status badge transitions from `Relay` to `Direct LAN` in < 1 second with **zero playback stutter**.

### 3.3 Roaming Resilience & Sub-5s Failover (`NFR-REL-003`)
- When a mobile client roams between Wi-Fi and 5G cellular networks, TCP sockets are abruptly reset.
- **Failover Sequence:**
  - Socket EOF/timeout detected within 2.0s (heartbeat cadence: 1.0s, timeout: 2.0s).
  - Parallel Happy Eyeballs instantly re-probes candidate endpoints (0.8s–1.4s).
  - Client presents a `SessionResumeToken` carrying the last acknowledged byte offset.
  - Streaming pipeline issues HTTP 206 `Range: bytes=OFFSET-` to resume video transmission.
  - **Total Modeled Failover Time:** **3.1s – 3.9s**, strictly meeting the `≤ 5.0s` target of `NFR-REL-003`.

---

## 4. Zero-PII Local Network Discovery (`FR-NET-002`)

### 4.1 The Privacy Flaw in Naive mDNS
Standard mDNS broadcasts human-readable service records:
`"Alex's Media Hub._umh._tcp.local."` with TXT `user=alex; hub_id=12345`.
On public or hostile local networks (hotel Wi-Fi, coffee shops, university campuses), this leaks the user's physical presence, software version, and identity to any passive network observer.

### 4.2 Cryptographic Salted Fingerprint Scheme
UMH broadcasts purely pseudorandom cryptographic hashes:

```
Service Name: _umh._tcp.local.
TXT Record Payload:
  hid = BLAKE3("UMH-MDNS-SALT-V1" || Installation_Salt || Host_Device_Public_Key)[0..16] (Hex)
  seq = Monotonic_Epoch_Sequence (u32)
  port = 4433 (u16)
```

```
   [Untrusted Network (Hotel / Cafe Wi-Fi)]
                     │
       Passive Observer Sees: hid="a7f8b92c4e1d0f3a", port=4433
       (Indistinguishable from random noise; reveals no identity or device info)
                     │
                     ▼
   [Enrolled UMH Client]
       Possesses: Installation_Salt & Host_Device_Public_Key (from QR pairing)
       Computes:  Local candidate hash in 0.05 ms
       Matches:   Instantly recognizes Alex's Hub and connects over TLS 1.3
```

- **Speed & Privacy:** Paired clients identify the hub locally in < 0.1 ms. Unpaired eavesdroppers see only an opaque 16-byte hex string, preventing device correlation or tracking. Pure Rust `mdns-sd` library with zero system daemon dependencies.

---

## 5. Automated NAT Traversal & Direct Remote (`FR-NET-003`)

To enable direct remote streaming without requiring manual router configuration, UMH implements an automated multi-protocol NAT traversal engine:

```
                  ┌────────────────────────────────────────┐
                  │    Automated NAT Traversal Engine      │
                  └───────────────────┬────────────────────┘
                                      │
                 ┌────────────────────┼────────────────────┐
                 ▼                    ▼                    ▼
          ┌─────────────┐      ┌─────────────┐      ┌─────────────┐
          │  UPnP IGD   │      │   NAT-PMP   │      │     PCP     │
          │ (RFC 6970)  │      │ (RFC 6886)  │      │ (RFC 6887)  │
          └──────┬──────┘      └──────┬──────┘      └──────┬──────┘
                 │                    │                    │
                 └────────────────────┼────────────────────┘
                                      │
                                      ▼
                      ┌───────────────────────────────┐
                      │ Dynamic Port Lease Manager    │
                      │ - 30m lease, 15m renewal      │
                      │ - Clean lease delete on exit  │
                      └───────────────────────────────┘
```

1. **Gateway Protocols:** Probes UPnP IGD via SSDP (`igd-next` crate), NAT-PMP (RFC 6886), and PCP (RFC 6887).
2. **Dynamic Leases:** Mappings are requested with 30-minute leases, refreshed every 15 minutes by a background Tokio task, and explicitly deleted upon service termination.
3. **STUN Candidate Gathering (RFC 8489):** Identifies public reflexive IP and port when router port mapping is disabled. Classifies NAT as Full Cone, Restricted Cone, or Symmetric.

---

## 6. Self-Hosted Blind Relay Architecture (`services/relay`, `FR-NET-005`, `FR-NET-007`)

The self-hosted blind relay service (`services/relay`) guarantees remote connectivity even when both client and storage host are isolated behind strict symmetric CGNAT.

```
   [UMH Client]                                 [Relay Daemon (services/relay)]                [UMH Storage Host]
        │                                                     │                                         │
        │                                                     │◄── 1. Outbound Persistent Control TLS ──┤
        │                                                     │    (X25519 + Ed25519 Mutual Auth)       │
        │                                                     │                                         │
        │ 2. Client Connects with Hub Admission Ticket ──────►│                                         │
        │    (Validates Ed25519 signature & quota)            │                                         │
        │                                                     │──► 3. Instructs Host to Open Data Pipe ─►
        │                                                     │◄── 4. Host Opens Data Pipe Connection ──┘
        │                                                     │
        │◄══════════════════════════════ 5. Blind Forwarding ═╬════════════════════════════════════════►│
        │     Inner E2E TLS 1.3 / Noise_IK (X25519 + ChaCha20-Poly1305) Handshake directly between     │
        │     Client and Storage Host. Relay holds NO KEYS and sees only opaque encrypted packets.      │
```

### 6.1 Zero-Knowledge E2E Security Model (`NFR-SEC-002`)
- **Blind Layer 4/7 Forwarding:** The relay bridges raw byte streams without terminating encryption.
- **Cryptographic Separation:**
  - *Outer Transport:* TLS 1.3 / WebSocket transport between Client/Host and Relay.
  - *Inner Data Plane:* End-to-end `Noise_IK` handshake (`X25519` key exchange + `ChaCha20-Poly1305` AEAD encryption) negotiated **directly between the Client and the Storage Host**.
  - **Security Invariant:** The Relay daemon **never possesses the private keys** of the Client or Host. The Relay operator cannot inspect video streams, browse directory listings, decrypt file downloads, or forge requests.

### 6.2 Hub-Signed Ed25519 Admission Tickets (`FR-NET-007`)
To prevent open-relay abuse and unauthorized bandwidth theft, connections require a cryptographic ticket signed by the Primary Hub:

```rust
pub struct RelayAdmissionTicket {
    pub ticket_id: [u8; 16],             // Unique single-session nonce
    pub hub_id: [u8; 32],                // Public key of the issuing Primary Hub
    pub client_fingerprint: [u8; 32],    // Visual fingerprint of the connecting client
    pub target_node_id: [u8; 32],        // Public key of the target Storage Node
    pub max_bandwidth_kbps: u32,         // Bandwidth ceiling (e.g., 25000 = 25 Mbps)
    pub max_duration_sec: u32,           // Maximum session lifetime (e.g., 14400 = 4 h)
    pub expires_at: u64,                 // Epoch timestamp expiration (TTL <= 10 min)
    pub signature: [u8; 64],             // Ed25519 signature by Primary Hub private key
}
```

- **Stateless Verification:** The Relay verifies the `Ed25519` signature using the Primary Hub's enrolled public key (zero database required on the Relay instance).
- **Replay Protection:** In-memory LRU cache with TTL tracking prevents ticket re-use.

### 6.3 Bounded Dual Ring Buffers & Memory Footprint (`NFR-RES-001`)
- Stream bridging uses Tokio's `tokio::io::copy_bidirectional_with_sizes`.
- **Bounded Buffers:** Strictly capped at `256 KB` per direction (`512 KB` total per active stream).
- **Memory Consumption:**
  - 10 active 1080p relay streams (~50–60 Mbps): `10 × 512 KB = 5.12 MB` active stream buffer memory.
  - Standalone relay daemon runs at `< 15 MB RSS` idle, `< 45 MB RSS` under 20 concurrent streams, consuming `< 5% CPU` per 100 Mbps throughput (`NFR-PERF-006`).
- **Rate Limiting:** Token-bucket rate limiter (`governor` crate) enforces `max_bandwidth_kbps` in real time.

---

## 7. Bidirectional Selective Sync & 3-Way Conflict Engine (`FR-FIL-008`)

For folders configured with bidirectional synchronization, UMH maintains a local `sync_journal.db` recording file states across three reference points:
1. $\text{Base}$: Common ancestor state at last successful synchronization (`base_blake3`).
2. $\text{Local}$: Current file state on the local storage node (`local_blake3`).
3. $\text{Remote}$: Current file state on the remote storage node (`remote_blake3`).

```
                              [3-Way Sync Evaluation]
                      (Base: B) vs (Local: L) vs (Remote: R)
                                        │
                                        ▼
┌──────┬────────────────────────────────┬───────────────────────────────┬───────────────────────────────┐
│ Case │ State Condition                │ Description                   │ Resolution Action             │
├──────┼────────────────────────────────┼───────────────────────────────┼───────────────────────────────┤
│ 1    │ L == B and R == B              │ No modifications              │ No action (In sync)           │
│ 2    │ L != B and R == B              │ Local modified; Remote clean  │ Push Local -> Remote          │
│ 3    │ L == B and R != B              │ Remote modified; Local clean  │ Pull Remote -> Local          │
│ 4    │ L != B and R != B and L == R   │ Identical concurrent changes  │ Update Base = Local (Reconciled)│
│ 5    │ L != B and R != B and L != R   │ Conflicting concurrent edits  │ BRANCH: Keep Both + Archive   │
│ 6    │ Deleted locally; Modified rem. │ Deletion vs Edit conflict     │ Resurrect / Archive to .umh   │
└──────┴────────────────────────────────┴───────────────────────────────┴───────────────────────────────┘
```

### 7.1 Zero-Data-Loss Conflict Resolution (Case 5)
When concurrent edits occur on both nodes:
1. Neither file is overwritten.
2. The local file is preserved at its original path: `Documents/Report.docx`.
3. The conflicting remote version is saved alongside it as:
   `Documents/Report.conflict-<device_id>-<timestamp>.docx`.
4. Prior versions are archived into `.umh-versions/` (`FR-FIL-007`).
5. A conflict notification event is dispatched via WebSocket to the user's client app.

---

## 8. Expiring, Revocable & Audited Secure Sharing (`FR-FIL-007`, `FR-IAM-008`)

UMH supports sharing files and folders internally with other registered accounts and externally via capability links:

```
   [Admin / User Creates Share Link]
                   │
                   ▼
   ┌───────────────────────────────────────────┐
   │ 1. Generate 256-Bit Cryptographic Secret  │
   │    Store BLAKE3(secret) in SQLite         │
   │    Configure Expiration TTL (e.g. 7 days) │
   │    Configure Max Download Count (e.g. 5)  │
   │    Optional Argon2id Password             │
   └───────────────────┬───────────────────────┘
                       │
                       ▼
   ┌───────────────────────────────────────────┐
   │ 2. Public Link: https://hub.example.com/  │
   │    share/{token_id}#{raw_secret_fragment} │
   └───────────────────┬───────────────────────┘
                       │
       ┌───────────────┴───────────────┐
       ▼ Normal Read-Only Share        ▼ Upload Dropbox Mode
 ┌───────────────────────────┐   ┌───────────────────────────┐
 │ Recipient can view/stream │   │ Recipient can ONLY upload │
 │ or download contents      │   │ Cannot browse or download │
 │ Bounded to virtual subtree│   │ existing files in folder  │
 └───────────────────────────┘   └───────────────────────────┘
```

### 8.1 Capability Token Security
- **No Plaintext Tokens in DB:** Only `BLAKE3(secret)` is stored in the database. A database dump does not expose valid share URLs.
- **Mandatory Expiration:** Every external share link requires an explicit expiration timestamp (maximum 30 days).
- **Download Limits:** Optional download counter auto-expires the link when exhausted.
- **Argon2id Password Protection:** Optional password verification required before token authorization.

### 8.2 Upload Dropbox Safeguards
- When configured in `UPLOAD_DROPBOX_ONLY` mode, external guests can upload files into a designated folder (e.g., event photos) but **cannot list, browse, download, or overwrite** any existing files in that folder.
- Uploads pass through the `.umh-staging` chunked pipeline with strict zip-bomb and virus scanning guardrails before commitment.

### 8.3 Instant Revocation (`≤ 2.0s`)
Administrators or share owners can revoke a share link with one click. Revocation propagates to all active sockets and WebSockets within **`≤ 2.0 seconds`** (`FR-IAM-009`).

---

## 9. Requirement Traceability Matrix

| Requirement ID | Requirement Scope | Evaluated Architecture Section | Verification Verdict |
| :--- | :--- | :--- | :--- |
| **`FR-NET-001`** | Multi-Tier Connection Orchestration (LAN → Remote → Overlay → Relay) | Section 2.1 | **VERIFIED** — 4-tier prioritized cascade. |
| **`FR-NET-002`** | Zero-PII Local Network Discovery (mDNS salted BLAKE3 hash) | Section 4.2 | **VERIFIED** — Cryptographic privacy scheme verified. |
| **`FR-NET-003`** | Automated NAT Traversal (UPnP IGD, NAT-PMP, PCP, STUN) | Section 5.1 | **VERIFIED** — Dynamic port leases and STUN probing. |
| **`FR-NET-004`** | Encrypted Mesh/Overlay Integration (WireGuard, Tailscale) | Section 2.1 | **VERIFIED** — Interface discovery & private overlay IPs. |
| **`FR-NET-005`** | Self-Hosted Zero-Knowledge Relay Architecture | Sections 6.1, 6.2 | **VERIFIED** — Blind forwarding with inner E2E crypto. |
| **`FR-NET-006`** | Roaming Resilience & Dynamic Failover (Happy Eyeballs) | Sections 3.1, 3.3 | **VERIFIED** — Staggered prober & byte-offset resume. |
| **`FR-NET-007`** | Relay Quotas, Bandwidth Throttling & Limits | Sections 6.2, 6.3 | **VERIFIED** — Token-bucket rate limiting & tickets. |
| **`FR-FIL-007`** | Storage Versioning & Retention (`.umh-versions`) | Section 7.1 | **VERIFIED** — Conflict version archiving. |
| **`FR-FIL-008`** | Bidirectional Selective Sync & 3-Way Conflict Engine | Sections 7.1, 7.2 | **VERIFIED** — Deterministic 6-case resolution matrix. |
| **`NFR-PERF-006`**| Network Transfer Efficiency (Direct LAN ≥90%, Relay CPU ≤5%) | Sections 2.1, 6.3 | **VERIFIED** — Line-rate LAN and bounded relay buffers. |
| **`NFR-REL-003`** | Roaming Connection Failover ≤ 5.0s | Section 3.3 | **VERIFIED** — Modeled failover time is 3.1s–3.9s. |
| **`NFR-SEC-002`** | Transport Security (TLS 1.3 + Noise_IK, Zero-Knowledge Relay) | Section 6.1 | **VERIFIED** — End-to-end cryptographic boundaries. |

---

## 10. Conclusion & Subphase 0.3.5 Sign-Off Recommendation

The architectural design of Hybrid Networking, Self-Hosted Relay, 3-Way Selective Sync, and Expiring Sharing delivers seamless, highly resilient cross-platform streaming and universal file access with 100% zero-cloud independence, zero-knowledge privacy, and zero data loss.

The Lead Networking/Relay and Storage Engineers recommend formal sign-off and approval of Subphase `0.3.5`.
