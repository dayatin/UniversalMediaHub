# Universal Media Hub (UMH) — WebAssembly Plugin Developer Manual

Universal Media Hub features an enterprise-grade, sandboxed plugin execution environment powered by **Wasmtime 29**. This guide explains how to develop, test, sandbox, and package WebAssembly plugins using the official `umh-pdk`.

---

## 1. Sandbox Architecture & Zero-Trust Security

All plugins execute in isolated WebAssembly instances with:
- **No Direct System Access:** Plugins cannot access the host filesystem, sockets, processes, or environment variables directly.
- **Deterministic Capability Granting:** Plugins declare required privileges in `plugin.manifest.json`. Any undeclared action is blocked at the host boundary.
- **Fuel-Metered Execution:** CPU execution is metered via Wasmtime fuel. Runaway loops or compute spikes trigger automatic execution traps.
- **Crash Isolation & Circuit Breakers:** A plugin trap or crash is isolated to that invocation. Three consecutive failures automatically trip the plugin into `Quarantined` status with an exponential backoff cooldown.

```
┌────────────────────────────────────────────────────────┐
│               Host Application (umh-plugins)           │
│  - Supervisor & Quarantine Circuit Breaker             │
│  - Host ABI Imports: umh_host::{log, scratch, fetch}   │
└──────────────────────────┬─────────────────────────────┘
                           │ Sandboxed Memory Boundary
                           ▼
┌────────────────────────────────────────────────────────┐
│             WebAssembly Sandboxed Instance             │
│  - Linear Memory Quota (max 64 MiB)                    │
│  - Fuel Execution Limit (5,000,000 units)              │
│  - PDK Dispatcher: umh_plugin_invoke(in_ptr, in_len)   │
└────────────────────────────────────────────────────────┘
```

---

## 2. Plugin Types

UMH currently supports two primary extension points:

### 2.1 Metadata Scrapers (`metadata_scraper`)
Invoked during media indexing or refresh to resolve enriched cinema and TV metadata (posters, backdrops, cast, ratings, synopsis) from third-party databases.
- Trait: `umh_pdk::MetadataScraperPlugin`
- Input: `ScrapeRequest` (query title, release year, media classification, external IDs).
- Output: `ScrapedMetadata` (normalized title, genres, artwork URLs, cast, rating).

### 2.2 Notification Sinks (`notification_sink`)
Invoked when significant system or media events occur (e.g. `media.indexed`, `user.login`, `backup.completed`, `disk.low_space`) to format and dispatch alerts to external services (Discord, Slack, Webhooks, Push).
- Trait: `umh_pdk::NotificationSinkPlugin`
- Input: `NotificationEvent` (event type, severity, message, timestamp, contextual key-values).
- Output: `Ok(())` or delivery failure error.

---

## 3. Developing with the Official PDK (`umh-pdk`)

### 3.1 Project Setup
Create a new Rust library targeting `cdylib`:

```toml
[package]
name = "my-umh-plugin"
version = "0.1.0"
edition = "2021"

[lib]
crate-type = ["cdylib"]

[dependencies]
umh-pdk = { path = "path/to/crates/umh-pdk" }
serde = { version = "1.0", features = ["derive"] }
serde_json = "1.0"
```

### 3.2 Implementing a Scraper
```rust
use umh_pdk::{
    export_metadata_scraper, host, MetadataScraperPlugin, ScrapeRequest, ScrapedMetadata,
};

#[derive(Default)]
pub struct MyMovieScraper;

impl MetadataScraperPlugin for MyMovieScraper {
    fn scrape(&mut self, request: ScrapeRequest) -> Result<ScrapedMetadata, String> {
        host::log_info(&format!("Scraping metadata for query: {}", request.query));

        // Optional: Check local scratch cache
        let cache_key = format!("cache:{}", request.query.to_lowercase());
        if let Some(data) = host::scratch_get(&cache_key) {
            if let Ok(cached) = serde_json::from_slice::<ScrapedMetadata>(&data) {
                return Ok(cached);
            }
        }

        // Perform scraping logic...
        let metadata = ScrapedMetadata {
            title: request.query.clone(),
            year: request.year.or(Some(2024)),
            plot: Some("Plot summary...".to_string()),
            genres: vec!["Sci-Fi".to_string()],
            rating: Some(8.9),
            ..Default::default()
        };

        // Save to scratch cache
        if let Ok(bytes) = serde_json::to_vec(&metadata) {
            let _ = host::scratch_set(&cache_key, &bytes);
        }

        Ok(metadata)
    }
}

export_metadata_scraper!(MyMovieScraper);
```

---

## 4. Manifest & Capability Declaration

Every plugin requires a declarative manifest named `plugin.manifest.json`:

```json
{
  "id": "org.example.scraper.cinemadb",
  "name": "CinemaDB Metadata Scraper",
  "version": "1.0.0",
  "description": "Enriches cinema libraries with artwork and metadata from CinemaDB.",
  "author": "Plugin Author",
  "license": "Apache-2.0 OR MIT",
  "plugin_type": "metadata_scraper",
  "wasm_sha256": "TO_BE_COMPUTED",
  "capabilities": [
    { "type": "media:read_metadata" },
    { "type": "network:outbound", "target": "api.cinemadb.org" },
    { "type": "storage:scratch_read_write" }
  ],
  "entrypoint": "umh_plugin_invoke"
}
```

### Supported Capabilities
- `{ "type": "media:read_metadata" }`: Permits reading media titles, years, and file paths.
- `{ "type": "network:outbound", "target": "<domain>" }`: Permits HTTP requests to the target domain or wildcard (e.g., `*.discord.com`).
- `{ "type": "storage:scratch_read_write" }`: Permits storing key-value pairs in isolated scratch memory (default quota: 4 MiB).
- `{ "type": "notification:dispatch" }`: Permits receiving system notification events.

---

## 5. Building, Hashing & Validating

1. **Compile to WebAssembly:**
   ```bash
   cargo build --target wasm32-wasip1 --release
   ```

2. **Compute SHA-256 Checksum:**
   ```bash
   umh-cli plugin hash --wasm target/wasm32-wasip1/release/my_plugin.wasm
   ```
   Paste the output hash into `plugin.manifest.json` under `"wasm_sha256"`.

3. **Verify Integrity & Capabilities:**
   ```bash
   umh-cli plugin validate --manifest plugin.manifest.json --wasm target/wasm32-wasip1/release/my_plugin.wasm
   ```

---

## 6. Starter Template

A complete, working starter template is located at [`templates/wasm-plugin`](file:///g:/universalMediaHub/templates/wasm-plugin):
- `Cargo.toml`: WebAssembly cdylib build settings.
- `plugin.manifest.json`: Validated capability configuration.
- `src/lib.rs`: Sample scraper with scratch cache and host logging.
- `README.md`: Step-by-step build instructions.
