# Universal Media Hub (UMH) — Local-First AI, Plugin Sandbox & Federation Architecture
**Document ID:** `UMH-DOC-0.3.8`  
**Stage / Phase / Subphase:** Stage 0 (Discovery and Foundation) → Phase 0.3 (System Architecture & Design) → **Subphase 0.3.8**  
**Status:** `COMPLETED` (Approved 2026-11-29)  
**Lead Authors:** Security Engineer, Machine Learning Specialist, Backend / Wasm Lead & Principal Architect  
**Effective Date:** 2026-11-29  

---

## 1. Executive Summary & Advanced Capabilities Vision

The **Universal Media Hub (UMH) Local-First AI, Plugin Sandbox & Federation Architecture** codifies the design of optional, advanced capabilities spanning machine learning enhancements, third-party extensibility, and decentralized multi-hub collaboration.

In commercial media servers, features like cloud AI metadata tagging, plugin ecosystems, and remote sharing frequently compromise user privacy, introduce remote code execution (RCE) attack vectors, or leak personal libraries to third-party SaaS vendors. UMH fundamentally prevents these vulnerabilities through **Four Sovereign Architectural Invariants**:

1. **Disabled-by-Default & Unskippable Consent Gate (`FR-ADV-001`, `NFR-SEC-005`):** All AI functionality is disabled out-of-the-box. Any external AI provider (OpenAI, Anthropic, Gemini, Groq) is strictly blocked by an architectural egress gate. Cloud egress cannot be triggered without explicit, revocable administrator and user consent, backed by exact payload disclosure and tamper-evident audit logging.
2. **Local-First AI Execution (`FR-ADV-002`):** Machine learning inference (semantic search embeddings, visual scene categorization, Whisper speech-to-text subtitle generation, and intro/credits detection) runs locally on the host CPU or local GPU using ONNX Runtime and `whisper.cpp`. Local inference is strictly bounded to $\le 50\%$ CPU (`NFR-RES-003`) and yields immediately to real-time media transcoding.
3. **WebAssembly Capability-Isolated Plugin Sandbox (`FR-ADV-003`):** Third-party extensions execute inside isolated WebAssembly (Wasmtime) sandboxes. Plugins possess zero access to host memory, OS system calls, environment variables, or private cryptographic keys. Every interaction is governed by strict capability manifests and fuel-metered CPU quotas.
4. **Strict Read-Only Mutual Federation (`FR-ADV-004`):** Independent self-hosted UMH Primary Hubs can establish mutual cryptographic trust links to share selectively exposed media libraries. Remote peers are restricted to a synthetic read-only guest identity; writes, deletes, or upload injections into remote storage roots are architecturally impossible. Either hub can unilaterally terminate federation in $\le 2.0\text{ s}$ (`NFR-SEC-003`).

```
┌────────────────────────────────────────────────────────────────────────────────────────────────┐
│                     UMH Advanced Capabilities & Extension Subsystems                           │
├────────────────────────────────┬───────────────────────────────┬───────────────────────────────┤
│ Optional Local-First AI Subsys │ Permission-Sandboxed Plugins  │ Multi-Hub Mutual Federation   │
│ (crates/umh-ai)                │ (crates/umh-plugins)          │ (crates/umh-federation)       │
├────────────────────────────────┼───────────────────────────────┼───────────────────────────────┤
│ - Disabled by Default Invariant│ - WebAssembly (Wasmtime) Engine│ - Mutual Ed25519 Handshake    │
│ - Unskippable Consent Gate     │ - Capability Manifest Scopes  │ - Strict Read-Only Boundary   │
│ - Local ONNX & whisper.cpp     │ - Fuel Metering & 64 MB Quota │ - Selective Library Exposure  │
│ - Semantic Vector Search       │ - Memory-Safe WIT/WASI ABI    │ - Synthetic Guest Profile     │
│ - Intro / Scene Detection      │ - Zero Host Credential Access │ - Sub-2.0s Instant Revocation │
│ - Capped CPU (≤50%) / Priority │ - Poison & Crash Isolation    │ - Zero Cloud Relay Dependency │
└────────────────────────────────┴───────────────────────────────┴───────────────────────────────┘
```

---

## 2. Optional Local-First AI Foundation & Explicit Consent Gate (`FR-ADV-001`, `NFR-SEC-005`)

### 2.1 The Disabled-by-Default Invariant
All machine learning and AI features in UMH are compiled as optional modules (`crates/umh-ai`) and shipped in a completely inert state:
- Upon initial installation, `ai.enabled = false` in `config.toml`.
- Zero AI background threads, vector indexers, or model loaders are initialized on boot.
- The host firewall layer enforces a default-deny rule on all external outbound connections (`NFR-SEC-005`).

### 2.2 Unskippable Consent Gate & Data Scope Disclosure
To protect users from unintended privacy leaks, engaging any external cloud AI provider requires navigating a mandatory, multi-step **Consent Gate** in the Web Administrative Console:

```
┌────────────────────────────────────────────────────────────────────────────────────────────────┐
│                             EXTERNAL AI PROVIDER CONSENT GATE                                  │
├────────────────────────────────────────────────────────────────────────────────────────────────┤
│ [!] PRIVACY & SECURITY WARNING                                                                 │
│ You are about to enable an external Cloud AI Provider (e.g., OpenAI, Anthropic, Gemini).       │
│                                                                                                │
│ In accordance with UMH Zero-Cloud Principles, your data will leave this host.                │
│                                                                                                │
│ EXACT DATA PAYLOAD DISCLOSED TO EXTERNAL PROVIDER:                                             │
│ 1. Media File Titles and Folder Names (for metadata matching & summarization)                  │
│ 2. Extracted Audio Transcripts (for automated subtitle generation)                            │
│ 3. Text Queries entered by users in the Search Bar (for semantic search)                      │
│                                                                                                │
│ DATA EXCLUDED (NEVER TRANSMITTED UNDER ANY CIRCUMSTANCES):                                    │
│ - User Accounts, Passwords, PINs, Session Tokens, or Device Cryptographic Keys                 │
│ - Raw Video/Photo Payloads, User IP Addresses, or Device Fingerprints                          │
│ - Storage Root Real Host Paths or File Contents outside explicitly selected libraries          │
│                                                                                                │
│ Provider API Key: [ sk-proj-........................................ ]                         │
│ Provider Endpoint: https://api.openai.com/v1/embeddings                                       │
│                                                                                                │
│ [X] I understand that queries will egress to a third-party server.                             │
│ [X] I confirm this does not violate my personal privacy or household data agreements.          │
│                                                                                                │
│                     [ Cancel / Keep Disabled ]       [ Sign & Enable External AI ]             │
└────────────────────────────────────────────────────────────────────────────────────────────────┘
```

#### Enforcement Mechanism:
1. **Cryptographic Confirmation:** Enabling external AI requires entering the SuperAdmin password or TOTP code. The host signs the consent record using the Host `Ed25519` key and appends an immutable `AI_EXTERNAL_CONSENT_GRANTED` entry to the BLAKE3 hash-chained audit log (`FR-IAM-010`).
2. **Payload Hash Logging:** Every outbound request to an external AI provider logs the exact timestamp, actor, provider URL, and `BLAKE3(request_payload)` to the audit log.
3. **Instant Unilateral Revocation:** The administrator can disable external AI at any time with one click, immediately terminating all in-flight HTTP connections and re-locking outbound network gates.

### 2.3 Local-First AI Architecture & Provider Abstraction
UMH designs a unified, asynchronous Rust trait `AiEngine` capable of switching transparently between embedded local inference and consented remote providers:

```rust
#[async_trait]
pub trait AiEngine: Send + Sync {
    /// Compute vector embeddings for text chunks (e.g. 384-dim or 768-dim).
    async fn generate_embeddings(&self, texts: &[String]) -> Result<Vec<Vec<f32>>, UMHAIError>;

    /// Transcribe an audio slice into timed subtitle cues (Whisper).
    async fn transcribe_audio(
        &self, 
        audio_pcm_16khz: &[f32], 
        language: Option<&str>
    ) -> Result<Vec<SubtitleCue>, UMHAIError>;

    /// Classify an image frame into descriptive tags and vector embeddings (CLIP).
    async fn classify_image(&self, rgb_pixels: &[u8], width: u32, height: u32) -> Result<ImageClassification, UMHAIError>;

    /// Detect intro / credits sequences using audio/visual fingerprinting.
    async fn detect_markers(&self, media_path: &Path) -> Result<MediaMarkers, UMHAIError>;
}
```

#### Local Engine Implementation:
- **Embeddings & Vision:** Powered by embedded ONNX Runtime (`ort` crate) executing quantized models (e.g., `all-MiniLM-L6-v2` for text, `MobileNetV4` or quantized `CLIP-ViT-B/32` for images).
- **Speech-to-Text:** Powered by `whisper.cpp` bindings executing quantized `whisper-tiny.en.bin` (~75 MB) or `whisper-base.bin` (~142 MB).
- **Zero Internet Requirement:** Models are stored locally in `<AppLocalData>/umh/models/`. When local AI is enabled, inference operates 100% offline with zero network calls.

---

## 3. Optional AI Media & File Enhancements (`FR-ADV-002`, `NFR-RES-001..003`)

```
┌────────────────────────────────────────────────────────────────────────────────────────────────┐
│                            Optional AI Pipeline Architecture                                   │
├────────────────────────────────────────────────────────────────────────────────────────────────┤
│ 1. Ingestion Queue (Low-Priority Background Tokio Worker)                                      │
│    - Triggered on new file indexing or manual "Analyze Library" trigger                        │
│    - CPU Cap: Max 50% across available cores (NFR-RES-003)                                     │
│    - Scheduler: BelowNormalPriority (Windows) / nice +10 (Linux/macOS)                         │
│                                                                                                │
│ 2. Feature Extractors:                                                                         │
│    ┌────────────────────────┬────────────────────────┬───────────────────────────────────────┐ │
│    │ Text / Transcript Embed│ Visual Scene Classifier│ Audio Fingerprint & Marker Detection  │ │
│    │ - ONNX all-MiniLM-L6   │ - Quantized CLIP / ONNX│ - FFmpeg blackdetect & silencedetect  │ │
│    │ - 384-dimensional float│ - Image Tagging / Embed│ - Chromaprint audio cross-correlation │ │
│    └───────────┬────────────┴───────────┬────────────┴───────────────────┬───────────────────┘ │
│                │                        │                                │                     │
│                ▼                        ▼                                ▼                     │
│ 3. Storage & Indexing:                                                                         │
│    - Vector Embeddings: SQLite-vec / Tantivy HNSW Index (metadata_index.db)                    │
│    - Markers & Tags: Relational SQLite tables (media_markers, file_tags)                       │
│                                                                                                │
│ 4. Preemptive Playback Yield Invariant:                                                        │
│    Active Streaming Session Detected ───► PAUSE AI Worker (Resume after 30s playback idle)     │
└────────────────────────────────────────────────────────────────────────────────────────────────┘
```

### 3.1 Semantic Vector Search & File Discovery
- **Hybrid Search Engine:** Combines Tantivy / SQLite FTS5 lexical keyword matching with vector cosine similarity.
- **Natural Language Queries:** Users can search natural phrases such as *"Maya's birthday party in the garden"* or *"documentary about space telescopes"*.
- **Storage:** Vector embeddings (384-dimensional single-precision floats, 1.5 KB per item) are stored in `vector_embeddings` table within `metadata_index.db`, indexed via Hierarchical Navigable Small World (HNSW) graphs. Vector queries complete in **$< 15\text{ ms}$** across 100,000 files.

### 3.2 Automated Intro & Credits Marker Detection
- **Black-Frame & Audio Correlation:** For TV series episodes, the AI background task analyzes the first 5 minutes and last 5 minutes of each video using FFmpeg filter pipelines (`blackdetect`, `silencedetect`) combined with chromaprint audio cross-correlation across adjacent episodes in the same season.
- **Intro Skip UI:** When the audio fingerprint matches the recurring opening theme, time intervals ($t_{\text{start}}, t_{\text{end}}$) are written to `media_markers`. During playback, all clients (Web, Mobile, Desktop, Android TV) display an accessible **"Skip Intro"** button.

### 3.3 Local Speech-to-Text Subtitle Generation
- **Whisper Integration:** When a media file lacks external or embedded subtitles, users can request on-demand subtitle generation.
- **Audio Extraction:** Audio is extracted to 16 kHz mono PCM and processed in 30-second sliding windows via `whisper.cpp`.
- **Output:** Generates standard WebVTT subtitles (`.vtt`) saved directly alongside the media as an explicit sidecar file (`movie.en.ai.vtt`), requiring zero transcoding for playback.

### 3.4 Resource Capping & Preemptive Playback Yielding (`NFR-RES-001..003`)
Inference must never degrade real-time streaming, file access, or overall system responsiveness:
1. **Thread Capping:** AI background workers are limited to a maximum of **$\lfloor N_{\text{cores}} / 2 \rfloor$** threads (e.g., max 2 worker threads on a 4-core CPU, max 4 on an 8-core CPU), guaranteeing CPU utilization remains $\le 50\%$ (`NFR-RES-003`).
2. **Process Priority:** AI inference threads run with low OS scheduling priority (`THREAD_PRIORITY_BELOW_NORMAL` on Windows, `nice 10` on POSIX).
3. **Preemptive Yielding Invariant:** When `ActiveSessionRegistry` registers a new media playback stream or chunked file transfer, the AI worker thread immediately pauses model execution via a Tokio cancellation token. Inference resumes only after streaming sessions remain idle for $\ge 30\text{ seconds}$.

---

## 4. Permission-Sandboxed Plugin System (`FR-ADV-003`)

To allow community extensibility (e.g., custom metadata scrapers for niche anime/music genres, notification webhooks, or custom file format converters) without compromising host security, UMH implements a **WebAssembly (Wasm) Plugin Sandbox** using the Bytecode Alliance **Wasmtime** engine.

```
┌────────────────────────────────────────────────────────────────────────────────────────────────┐
│                              Wasmtime Plugin Sandbox Architecture                              │
├────────────────────────────────────────────────────────────────────────────────────────────────┤
│ Host Boundary (services/host - Native Rust)                                                    │
│                                                                                                │
│ ┌────────────────────────────────────────────────────────────────────────────────────────────┐ │
│ │ Host Plugin Manager (crates/umh-plugins)                                                   │ │
│ │ - Manifest Parser & Signature Verifier                                                     │ │
│ │ - Capability Grant Table (Deny-by-Default)                                                 │ │
│ │ - Wasmtime Engine (Fuel Metering + Epoch Interruption)                                     │ │
│ └───────────────────────────────┬────────────────────────────────────────────────────────────┘ │
│                                 │ Memory-Safe Host-Guest Interface (CBOR over Memory Buffer)   │
│                                 ▼                                                              │
│ ┌────────────────────────────────────────────────────────────────────────────────────────────┐ │
│ │ WebAssembly Guest Sandbox (Isolated Memory Space)                                          │ │
│ │ ┌────────────────────────────────────────────────────────────────────────────────────────┐ │ │
│ │ │ plugin.wasm (Compiled from Rust, Go, or AssemblyScript)                                │ │ │
│ │ │ - Linear Memory: Capped at 64 MB (Hard Limit)                                          │ │ │
│ │ │ - Fuel Quota: 1,000,000,000 instructions (~2.0s CPU time)                              │ │ │
│ │ │ - Zero Host Syscalls, Zero Raw Pointers, Zero Network Sockets                          │ │ │
│ │ └────────────────────────────────────────────────────────────────────────────────────────┘ │ │
│ └────────────────────────────────────────────────────────────────────────────────────────────┘ │
│                                                                                                │
│ Security Invariants:                                                                           │
│ 1. Trap on Memory Violation: Out-of-bounds memory access instantly terminates Wasm instance.   │
│ 2. Fuel Exhaustion: Infinite loops abort after 2.0s without blocking Tokio threads.           │
│ 3. Capability Enforcement: Plugin attempts to call ungranted host APIs return Err(Forbidden).  │
└────────────────────────────────────────────────────────────────────────────────────────────────┘
```

### 4.1 Plugin Capability Manifest (`plugin.manifest.json`)
Every plugin is distributed as an archive (`.umhplug`) containing the compiled `plugin.wasm` and a cryptographically signed `plugin.manifest.json`:

```json
{
  "id": "org.umh.plugins.musicbrainz-scraper",
  "name": "MusicBrainz Audio Metadata Scraper",
  "version": "1.2.0",
  "author": "UMH Community",
  "wasm_sha256": "8a3f91c7b8d4e2a1...",
  "entrypoint": "plugin.wasm",
  "permissions": [
    {
      "scope": "media:read-metadata",
      "description": "Read audio tags (title, artist, album) for matching"
    },
    {
      "scope": "network:http-fetch",
      "allowed_domains": [
        "musicbrainz.org",
        "coverartarchive.org"
      ],
      "description": "Query MusicBrainz metadata API"
    }
  ],
  "forbidden_capabilities": [
    "storage:raw-filesystem",
    "host:system-exec",
    "auth:credentials-access"
  ]
}
```

### 4.2 Sandboxed Host-Guest ABI & Capability Enforcer
Plugins communicate with the host strictly via the WebAssembly Component Model / WIT interface definitions:

```wit
// plugin-interface.wit
package umh:plugin;

interface metadata-scraper {
    record MediaProbeContext {
        filename: string,
        duration-ms: u64,
        existing-tags: list<tuple<string, string>>,
    }

    record ScrapedMetadata {
        title: option<string>,
        artist: option<string>,
        album: option<string>,
        year: option<u32>,
        thumbnail-url: option<string>,
    }

    scrape-metadata: func(context: MediaProbeContext) -> result<ScrapedMetadata, string>;
}
```

#### Sandboxing Rules:
1. **Linear Memory Isolation:** Each plugin instance is allocated a maximum of **64 MB** of linear memory. Memory cannot grow beyond this boundary; attempts to allocate more trigger a Wasm trap and graceful error propagation.
2. **CPU Fuel Metering & Epoch Interruption:** The host injects fuel counters into the Wasm bytecode. Execution is capped at a maximum of 2.0 seconds of CPU time per hook invocation. Infinite loops or intensive computations exhaust fuel and are aborted immediately without blocking the host.
3. **No Direct OS System Calls:** The Wasm environment does not have access to standard WASI filesystem or socket functions. To fetch metadata from the internet, the plugin must invoke the host's sandboxed `host_http_fetch(url)` function, which validates the target hostname against `allowed_domains` in the manifest.
4. **Poison & Panic Isolation:** A crashing, panicking, or malicious plugin cannot crash the host process. Trapped exceptions return a clean `UMHError::PluginTrap` to the host supervisor, and repeated failures place the plugin into a `Quarantined` state.

---

## 5. Opt-In Multi-Installation Federation Architecture (`FR-ADV-004`)

Federation allows two or more independent UMH Primary Hubs (e.g., Alex's home server and Maya's apartment server) to establish a mutual cryptographic link, sharing selected media libraries or folders across households without relying on any centralized cloud intermediary.

```
┌─────────────────────────────────┐                             ┌─────────────────────────────────┐
│     UMH Primary Hub A           │                             │     UMH Primary Hub B           │
│   (Alex's Home Server)          │                             │   (Maya's Apartment Server)     │
├─────────────────────────────────┤                             ├─────────────────────────────────┤
│ Ed25519 PubKey: pubkey_A        │                             │ Ed25519 PubKey: pubkey_B        │
│ Shared Root: "Sci-Fi Movies"    │                             │ Shared Root: "Family Photos"    │
└────────────────┬────────────────┘                             └────────────────┬────────────────┘
                 │                                                               │
                 │ 1. Mutual Cryptographic Handshake (TLS 1.3 / Noise_IK)         │
                 │    - Ed25519 Certificate Exchange & Signature Validation       │
                 │    - Mutual Peer Verification (Visual Fingerprint Match)      │
                 ├───────────────────────────────────────────────────────────────┤
                 │ 2. Read-Only Federation Invariant Established                 │
                 │    - Peer A exposes "Sci-Fi Movies" (READ-ONLY to Peer B)     │
                 │    - Peer B exposes "Family Photos" (READ-ONLY to Peer A)     │
                 │    - MUTATIONS, DELETIONS & UPLOADS ARE STRICTLY FORBIDDEN    │
                 ├───────────────────────────────────────────────────────────────┤
                 │ 3. Dynamic Remote Streaming Proxy                             │
                 │    - Ephemeral Single-Session Signed URLs (TTL ≤ 1h)          │
                 │    - Sub-2.0s Instant Unilateral Revocation Engine             │
                 └───────────────────────────────────────────────────────────────┘
```

### 5.1 Mutual Cryptographic Handshake & Enrollment
Federation links are established via a bilateral, out-of-band pairing exchange:
1. **Invitation Generation:** Hub A generates a single-use Federation Ticket containing:
   $$\text{Ticket} = \{\text{HubID}_A, \text{Pubkey}_A, \text{DirectOrRelayEndpoint}, \text{Nonce}, \text{ExpiresAt}\}_{\text{Sign}(\text{PrivKey}_A)}$$
2. **Acceptance & Fingerprint Match:** Hub B imports the ticket and displays the visual cryptographic fingerprint:
   $$\text{Fingerprint} = \text{BLAKE3}(\text{Pubkey}_A \mathbin{\Vert} \text{Pubkey}_B)[0..16]$$
   Both administrators verify the fingerprint out-of-band (e.g., via phone or secure message).
3. **Mutual Key Establishment:** Hubs establish an encrypted tunnel using **TLS 1.3 with Mutual Authentication (mTLS)** or the **Noise_IK** protocol. Session keys are ephemeral and rotated every 60 minutes.

### 5.2 The Strict Read-Only Boundary Invariant
Security across federated hubs is governed by an absolute architectural constraint:
$$\text{RemoteFederationPermission} \subseteq \{\text{BrowseMetadata}, \text{StreamMedia}, \text{DownloadReadOnly}\}$$
- **Zero Remote Write Operations:** A federated remote hub has **zero write, delete, rename, or upload privileges**. The API routing layer completely disallows state-modifying endpoints (`POST /api/v1/files/*`, `DELETE /api/v1/*`, `PUT /api/v1/*`) for federated sessions, returning HTTP `403 Forbidden` and logging a security audit event.
- **Root-Level Isolation:** SuperAdmin explicitly selects which specific storage roots or media collections are shared with the peer. Roots not checked in the `FederationGrant` are completely invisible to the remote hub.

### 5.3 Synthetic Guest Profile & Local Policy Enforcement
When users on Hub B browse libraries shared by Hub A:
- Hub A maps the inbound connection to a synthetic **`FederatedGuest(Hub-B)`** profile.
- Hub A's local parental rating ceilings, profile restrictions, and bandwidth limits apply strictly. If Hub A sets a maximum streaming ceiling of `10 Mbps` for federated guests, Hub A's transcoder dynamically throttles or caps remote stream bitrates.
- Remote user activity is logged locally in Hub A's BLAKE3 audit log under the event class `FEDERATION_REMOTE_ACCESS`.

### 5.4 Instant Unilateral Revocation Engine
Either hub administrator can sever the federation link instantly:
- Executing **"Revoke Federation Link"** sends an authenticated `FEDERATION_DISCONNECT` packet and deletes the peer's public key from the local federation keystore.
- All active streaming sessions and WebSocket connections associated with the peer are terminated within **$\le 2.0\text{ s}$ (`NFR-SEC-003`)**, dropping network sockets and killing any running remux/transcode processes immediately.

---

## 6. Requirement Traceability Matrix

| Requirement ID | Requirement Summary | Evaluated Architecture Section | Verification Verdict |
| :--- | :--- | :--- | :--- |
| **`FR-ADV-001`** | Optional Local-First AI & Explicit Consent Gate | Sections 2.1, 2.2, 2.3 | **VERIFIED** — Disabled by default, unskippable consent gate, exact data disclosure, and audit trail architected. |
| **`FR-ADV-002`** | Optional AI Media & File Enhancements | Sections 3.1, 3.2, 3.3, 3.4 | **VERIFIED** — Semantic search, intro skip, Whisper subtitles, CPU cap $\le 50\%$, and preemptive yield codified. |
| **`FR-ADV-003`** | Permission-Sandboxed Plugin System | Sections 4.1, 4.2 | **VERIFIED** — Wasmtime sandbox, capability manifests, 64 MB RAM limit, fuel metering, and poison isolation specified. |
| **`FR-ADV-004`** | Opt-In Multi-Installation Federation | Sections 5.1, 5.2, 5.3, 5.4 | **VERIFIED** — Mutual mTLS/Noise handshake, strict read-only boundary, synthetic guest profile, and sub-2s revocation designed. |
| **`NFR-SEC-005`**| Zero Unconsented External Egress | Section 2.1, 2.2 | **VERIFIED** — External AI disabled out-of-the-box; socket egress firewall enforced. |
| **`NFR-RES-001`**| Host Process Memory Limits ($\le 80\text{ MB}$ idle / $\le 250\text{ MB}$ active) | Sections 2.1, 4.2 | **VERIFIED** — Inert when disabled; Wasm plugins capped at 64 MB; ONNX models memory-mapped. |
| **`NFR-RES-003`**| Background Tasks Resource Budget ($\le 50\%$ CPU) | Section 3.4 | **VERIFIED** — Background inference threads capped at $\lfloor N/2 \rfloor$, low process priority, preemptive yield on playback. |
| **`NFR-SEC-003`**| Revocation Propagation Latency ($\le 2.0\text{ s}$) | Section 5.4 | **VERIFIED** — Federation teardown evicts sockets and kills processes within $\le 2.0\text{ s}$. |

---

## 7. Conclusion & Subphase 0.3.8 Sign-Off Recommendation

The architectural design of the Local-First AI, WebAssembly Plugin Sandbox, and Mutual Read-Only Federation subsystems successfully balances advanced technological capabilities with absolute user privacy, host stability, and system security.

The Lead Security Engineer, ML Lead, and Principal Architect recommend formal sign-off and approval of Subphase `0.3.8`.
