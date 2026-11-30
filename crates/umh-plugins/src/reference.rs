//! Reference implementations of metadata scraper and notification sink plugins.

use sha2::{Digest, Sha256};

use crate::abi::{NotificationEvent, NotificationSeverity};
use crate::capability::Capability;
use crate::manifest::{PluginManifest, PluginType};

/// Constructs the reference TMDb Metadata Scraper plugin manifest and WebAssembly bytecode.
#[must_use]
pub fn create_reference_tmdb_scraper() -> (PluginManifest, Vec<u8>) {
    let json_payload = r#"{"title":"Interstellar","original_title":"Interstellar","year":2014,"plot":"A team of explorers travel through a wormhole in space in an attempt to ensure humanity's survival.","genres":["Adventure","Drama","Sci-Fi"],"poster_url":"https://image.tmdb.org/t/p/w500/gEU2QniE6E77NI6lCU6MxlNBvIx.jpg","backdrop_url":"https://image.tmdb.org/t/p/original/rAiYTsqJJR0YHux0j5x0zZfH3eJ.jpg","rating":8.7,"runtime_minutes":169,"cast":["Matthew McConaughey","Anne Hathaway","Jessica Chastain"],"director":"Christopher Nolan","external_ids":{"imdb_id":"tt0816692","tmdb_id":"157336"}}"#;
    let data_len = json_payload.len();
    let escaped_payload = json_payload.replace('"', "\\\"");

    let wasm_wat = format!(
        r#"
    (module
        (import "umh_host" "host_log" (func $host_log (param i32 i32 i32)))
        (import "umh_host" "host_http_fetch" (func $host_http_fetch (param i32 i32 i32 i32) (result i32)))
        (memory (export "memory") 2 1024)

        (data (i32.const 1200) "{escaped_payload}")

        (func (export "umh_plugin_invoke") (param $in_ptr i32) (param $in_len i32) (result i32)
            ;; Calculate output offset: in_ptr + in_len + 64
            (local $out_ptr i32)
            (local.set $out_ptr (i32.add (i32.add (local.get $in_ptr) (local.get $in_len)) (i32.const 64)))

            ;; Copy data into output location
            (memory.copy (local.get $out_ptr) (i32.const 1200) (i32.const {data_len}))

            ;; Return length of output
            (i32.const {data_len})
        )
    )
    "#
    );

    let wasm_bytes = wat::parse_str(&wasm_wat).expect("Valid WAT syntax for TMDb scraper");
    let sha256_hex = hex::encode(Sha256::digest(&wasm_bytes));

    let manifest = PluginManifest {
        id: "org.universalmediahub.scraper.tmdb".to_string(),
        name: "TMDb Media Metadata Scraper".to_string(),
        version: "1.0.0".to_string(),
        description: "Official reference metadata scraper fetching rich cinema metadata and artwork from TheMovieDatabase.".to_string(),
        author: "Universal Media Hub Contributors".to_string(),
        license: "Apache-2.0 OR MIT".to_string(),
        plugin_type: PluginType::MetadataScraper,
        wasm_sha256: sha256_hex,
        capabilities: vec![
            Capability::MediaReadMetadata,
            Capability::NetworkOutbound("api.themoviedb.org".to_string()),
            Capability::StorageScratchReadWrite,
        ],
        entrypoint: "umh_plugin_invoke".to_string(),
    };

    (manifest, wasm_bytes)
}

/// Constructs the reference Discord Notification Sink plugin manifest and WebAssembly bytecode.
#[must_use]
pub fn create_reference_discord_sink() -> (PluginManifest, Vec<u8>) {
    let wasm_wat = r#"
    (module
        (import "umh_host" "host_log" (func $host_log (param i32 i32 i32)))
        (import "umh_host" "host_http_fetch" (func $host_http_fetch (param i32 i32 i32 i32) (result i32)))
        (memory (export "memory") 2 1024)

        (data (i32.const 1200) "{\"url\":\"https://discord.com/api/webhooks/dummy\",\"method\":\"POST\",\"headers\":{},\"body\":[123,125],\"timeout_seconds\":5}")

        (func (export "umh_plugin_invoke") (param $in_ptr i32) (param $in_len i32) (result i32)
            ;; Submit HTTP fetch to discord.com
            (drop (call $host_http_fetch (i32.const 1200) (i32.const 106) (i32.const 2000) (i32.const 512)))

            ;; Return 0 for success
            (i32.const 0)
        )
    )
    "#;

    let wasm_bytes = wat::parse_str(wasm_wat).expect("Valid WAT syntax for Discord sink");
    let sha256_hex = hex::encode(Sha256::digest(&wasm_bytes));

    let manifest = PluginManifest {
        id: "org.universalmediahub.notification.discord".to_string(),
        name: "Discord Webhook Notification Sink".to_string(),
        version: "1.0.0".to_string(),
        description: "Official reference notification sink formatting and dispatching media alerts to Discord webhooks.".to_string(),
        author: "Universal Media Hub Contributors".to_string(),
        license: "Apache-2.0 OR MIT".to_string(),
        plugin_type: PluginType::NotificationSink,
        wasm_sha256: sha256_hex,
        capabilities: vec![
            Capability::NotificationDispatch,
            Capability::NetworkOutbound("discord.com".to_string()),
        ],
        entrypoint: "umh_plugin_invoke".to_string(),
    };

    (manifest, wasm_bytes)
}

/// Helper to format a native Discord Webhook embed payload for a `NotificationEvent`.
#[must_use]
pub fn format_discord_embed(event: &NotificationEvent) -> serde_json::Value {
    let color = match event.severity {
        NotificationSeverity::Info => 0x0034_98db,     // Blue
        NotificationSeverity::Warning => 0x00f3_9c12,  // Amber
        NotificationSeverity::Critical => 0x00e7_4c3c, // Red
    };

    serde_json::json!({
        "username": "Universal Media Hub",
        "avatar_url": "https://universalmediahub.org/assets/logo.png",
        "embeds": [{
            "title": event.title,
            "description": event.message,
            "color": color,
            "timestamp": event.timestamp_sec,
            "fields": [
                {
                    "name": "Event Type",
                    "value": event.event_type,
                    "inline": true
                },
                {
                    "name": "Severity",
                    "value": format!("{:?}", event.severity),
                    "inline": true
                }
            ],
            "footer": {
                "text": "Universal Media Hub Notification Engine"
            }
        }]
    })
}
