# Universal Media Hub (UMH) — WebAssembly Plugin Starter Template

This template demonstrates how to author, test, compile, and distribute a WebAssembly plugin for Universal Media Hub using the official `umh-pdk` crate.

---

## 1. Prerequisites

1. Install the Rust toolchain (1.85+ recommended):
   ```bash
   rustup update stable
   ```

2. Add the WebAssembly target (`wasm32-wasip1` or `wasm32-unknown-unknown`):
   ```bash
   rustup target add wasm32-wasip1
   ```

---

## 2. Project Structure

```
templates/wasm-plugin/
├── Cargo.toml               # Cargo package configuration
├── plugin.manifest.json     # Declarative plugin security manifest
├── src/
│   └── lib.rs               # Plugin logic and entrypoint registration
└── README.md                # This guide
```

---

## 3. Building the Plugin

Compile the plugin into optimized WebAssembly bytecode:

```bash
cargo build --target wasm32-wasip1 --release
```

The compiled artifact will be located at:
`target/wasm32-wasip1/release/umh_sample_scraper.wasm`

---

## 4. Calculating the Cryptographic Checksum

UMH verifies plugin integrity against the cryptographic SHA-256 hash declared in `plugin.manifest.json`.

On Windows (PowerShell):
```powershell
(Get-FileHash target/wasm32-wasip1/release/umh_sample_scraper.wasm -Algorithm SHA256).Hash.ToLower()
```

On Linux / macOS:
```bash
sha256sum target/wasm32-wasip1/release/umh_sample_scraper.wasm | awk '{print $1}'
```

Update `plugin.manifest.json` with this hash:
```json
{
  "wasm_sha256": "your_sha256_hash_here"
}
```

---

## 5. Security Capabilities

All plugins are sandboxed in Wasmtime environments with zero default host access. You must explicitly declare required capabilities in `plugin.manifest.json`:

| Capability JSON | Description |
|---|---|
| `{"type": "media:read_metadata"}` | Read media queries, titles, and IDs |
| `{"type": "network:outbound", "target": "<domain>"}` | Permitted outbound domain for HTTP requests |
| `{"type": "storage:scratch_read_write"}` | Access to private, quota-limited scratch storage |
| `{"type": "notification:dispatch"}` | Permission to receive system notification events |

---

## 6. Testing & Packaging

You can test your plugin logic natively using `cargo test`, or load the compiled `.wasm` directly into your UMH server instance via the Developer CLI or REST API:

```bash
umh-cli plugin validate --manifest plugin.manifest.json --wasm target/wasm32-wasip1/release/umh_sample_scraper.wasm
```
