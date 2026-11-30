# Universal Media Hub (UMH) — Developer Guide

Welcome to the Universal Media Hub (UMH) Developer Ecosystem. This guide provides comprehensive instructions for integrating with UMH via official Client SDKs, consuming REST and WebSocket APIs, and building automated media workflows.

---

## 1. Architecture Overview

Universal Media Hub is architected around a high-performance Rust core, strict zero-trust cryptographic isolation, and an extensible WebAssembly plugin sandbox:

```
┌────────────────────────────────────────────────────────┐
│                   Developer Clients                    │
│   Web / React Native  │   Rust Applications   │ Python │
│   @universalmediahub  │       umh-sdk         │  SDK   │
└───────────────────────┴───────────────────────┴────────┘
                            ▲
                            │ HTTPS / REST / WebSockets
                            ▼
┌────────────────────────────────────────────────────────┐
│              Universal Media Hub Host API              │
│       Axum 0.8  •  OpenAPI 3.1  •  Scalar Docs         │
├──────────────────────────┬─────────────────────────────┤
│  Core Domain Services    │   Extensibility Runtime     │
│  - Media & Transcoding   │   - Wasmtime Engine         │
│  - Indexing & Search     │   - Capability Enforcement  │
│  - Cryptographic Auth    │   - umh-pdk ABI Integration │
└──────────────────────────┴─────────────────────────────┘
```

---

## 2. Interactive Documentation & OpenAPI Specification

UMH embeds interactive API documentation and the OpenAPI 3.1 specification directly into the core binary:

- **Interactive Explorer (Scalar):** Navigate to `http://localhost:8080/docs` or `http://localhost:8080/api/docs`.
- **OpenAPI 3.1 Spec (JSON):** Available at `http://localhost:8080/api/openapi.json` or in the repository at [`docs/api/openapi.json`](file:///g:/universalMediaHub/docs/api/openapi.json).
- **OpenAPI 3.1 Spec (YAML):** Available in the repository at [`docs/api/openapi.yaml`](file:///g:/universalMediaHub/docs/api/openapi.yaml).

---

## 3. Authentication & API Tokens

All requests against protected endpoints require authentication via either:
1. **HTTP-only Session Cookie** (for browser web applications).
2. **Bearer Token Authorization Header:**
   ```http
   Authorization: Bearer <TOKEN>
   ```

### Generating Personal Access Tokens (PAT)
For automated scripts, CI/CD pipelines, and SDK clients, generate a persistent Personal Access Token using `umh-cli`:

```bash
umh-cli token generate --name "automation-worker"
```

Output:
```text
=== Personal Access Token Generated ===
  Token Label   : automation-worker
  Secret Token  : umh_pat_879c4caff119707aa0e9a91a5bf25795c8bd3bec74264854bf21ca7607baaff3
  Fingerprint   : 0bedd856209f015ba97c85622ef4779916e189bc0abc1a4f0505b71c4930be2a
```

Set the token in your environment:
```bash
export UMH_API_TOKEN="umh_pat_..."
```

---

## 4. Official Client SDKs

UMH ships three official, zero-dependency client SDKs tailored for TypeScript, Rust, and Python.

### 4.1 TypeScript SDK (`@universalmediahub/sdk`)

Located at [`packages/sdk-ts`](file:///g:/universalMediaHub/packages/sdk-ts).

#### Installation
```bash
npm install @universalmediahub/sdk
```

#### Usage Example
```typescript
import { UmhClient, UmhWebSocketClient } from '@universalmediahub/sdk';

const client = new UmhClient({
  baseUrl: 'http://localhost:8080',
  token: process.env.UMH_API_TOKEN,
});

async function main() {
  // Check system health
  const health = await client.getHealth();
  console.log(`System status: ${health.status}, version: ${health.version}`);

  // Query media items
  const media = await client.listMedia({ limit: 10, media_type: 'movie' });
  for (const item of media.items) {
    console.log(`[${item.year}] ${item.title} - ${item.duration_seconds}s`);
  }

  // Subscribe to real-time events over WebSocket
  const ws = new UmhWebSocketClient({
    baseUrl: 'ws://localhost:8080',
    token: process.env.UMH_API_TOKEN,
  });

  ws.on('media.indexed', (event) => {
    console.log('New media indexed:', event.payload.title);
  });

  ws.connect();
}

main().catch(console.error);
```

---

### 4.2 Rust SDK (`umh-sdk`)

Located at [`crates/umh-sdk`](file:///g:/universalMediaHub/crates/umh-sdk).

#### Adding Dependency
In your `Cargo.toml`:
```toml
[dependencies]
umh-sdk = { path = "path/to/crates/umh-sdk" }
tokio = { version = "1", features = ["full"] }
```

#### Usage Example
```rust
use umh_sdk::client::UmhClient;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut client = UmhClient::new("http://localhost:8080")?;
    client.set_token("umh_pat_your_token_here");

    // Ping the server
    let ping = client.ping().await?;
    println!("Server online: {}, timestamp: {}", ping.pong, ping.timestamp_ms);

    // Fetch system health
    let health = client.health().await?;
    println!("Health: {}, Node: {}", health.status, health.node_id);

    // Query media library
    let library = client.list_media(Some(20), None).await?;
    println!("Total media items: {}", library.total);
    for item in library.items {
        println!(" - {} ({:?})", item.title, item.year);
    }

    Ok(())
}
```

---

### 4.3 Python SDK (`universalmediahub-py`)

Located at [`packages/sdk-py`](file:///g:/universalMediaHub/packages/sdk-py).

#### Installation
```bash
pip install universalmediahub
```

#### Usage Example
```python
import os
from universalmediahub import UmhClient

client = UmhClient(
    base_url="http://localhost:8080",
    token=os.getenv("UMH_API_TOKEN"),
)

# Verify connectivity
ping = client.ping()
print(f"Ping successful: {ping.pong} ({ping.timestamp_ms} ms)")

# Query system diagnostics
info = client.get_system_info()
print(f"Node Role: {info.role}, Uptime: {info.uptime_seconds}s")

# List media library
media = client.list_media(limit=10, media_type="movie")
for item in media.items:
    print(f"• {item.title} ({item.year}) - Rating: {item.rating}/10")
```

---

## 5. Developer CLI (`umh-cli`)

The official `umh-cli` tool provides essential utilities during development:

```bash
# Validate a plugin manifest and check Wasm checksum
umh-cli plugin validate --manifest plugin.manifest.json --wasm plugin.wasm

# Calculate SHA-256 hash of a compiled Wasm binary
umh-cli plugin hash --wasm target/wasm32-wasip1/release/plugin.wasm

# Generate Personal Access Tokens
umh-cli token generate --name ci-agent

# Probe server status and measure RTT latency
umh-cli ping --url http://localhost:8080
```
