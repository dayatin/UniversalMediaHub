//! WebAssembly Host ABI and data exchange structures.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use crate::error::{PluginError, PluginResult};

/// Media domain type for metadata scraping.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScrapeMediaType {
    /// Feature film or standalone movie.
    Movie,
    /// Television or web series.
    Series,
    /// Single episode of a series.
    Episode,
    /// Musical track or album.
    Music,
}

/// Request parameters supplied to a metadata scraper plugin.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScrapeRequest {
    /// Primary search title / query string.
    pub query: String,
    /// Optional release year filter.
    pub year: Option<u32>,
    /// Classification of media item.
    pub media_type: ScrapeMediaType,
    /// Optional known external IDs (e.g., "imdb_id" -> "tt0111161").
    pub external_ids: HashMap<String, String>,
}

/// Normalized metadata returned by a scraper plugin.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScrapedMetadata {
    /// Primary display title.
    pub title: String,
    /// Original language title if applicable.
    pub original_title: Option<String>,
    /// Release year.
    pub year: Option<u32>,
    /// Overview / plot summary.
    pub plot: Option<String>,
    /// Associated genres (e.g., "Action", "Sci-Fi").
    pub genres: Vec<String>,
    /// URL to primary poster artwork.
    pub poster_url: Option<String>,
    /// URL to widescreen backdrop artwork.
    pub backdrop_url: Option<String>,
    /// Community rating (0.0 to 10.0 scale).
    pub rating: Option<f32>,
    /// Duration in minutes.
    pub runtime_minutes: Option<u32>,
    /// Key actors / cast members.
    pub cast: Vec<String>,
    /// Director or creator name.
    pub director: Option<String>,
    /// Additional provider-specific external IDs.
    pub external_ids: HashMap<String, String>,
}

/// Severity classification for system notification events.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NotificationSeverity {
    /// Informational status update.
    Info,
    /// Warning requiring attention.
    Warning,
    /// Critical alert.
    Critical,
}

/// System or media event dispatched to notification sink plugins.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NotificationEvent {
    /// Standardized event identifier (e.g., "media.indexed", "device.paired").
    pub event_type: String,
    /// Short notification title.
    pub title: String,
    /// Descriptive message body.
    pub message: String,
    /// Unix timestamp in seconds.
    pub timestamp_sec: u64,
    /// Severity level.
    pub severity: NotificationSeverity,
    /// Optional contextual key-value pairs.
    pub details: HashMap<String, String>,
}

/// Sandboxed HTTP request submitted from a plugin to the host.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginHttpRequest {
    /// HTTP method (e.g., "GET", "POST").
    pub method: String,
    /// Target destination URL.
    pub url: String,
    /// Request headers.
    pub headers: HashMap<String, String>,
    /// Optional body payload.
    pub body: Option<Vec<u8>>,
    /// Optional request timeout in seconds.
    pub timeout_seconds: Option<u32>,
}

/// Sandboxed HTTP response returned from the host to the plugin.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginHttpResponse {
    /// HTTP status code (e.g., 200, 404).
    pub status: u16,
    /// Response headers.
    pub headers: HashMap<String, String>,
    /// Response body bytes.
    pub body: Vec<u8>,
}

/// Host execution context and scratch storage for a sandboxed plugin instance.
#[derive(Debug, Clone, Default)]
pub struct HostContext {
    /// In-memory key-value scratch storage for the plugin.
    scratch: HashMap<String, Vec<u8>>,
    /// Total bytes currently stored in scratch.
    scratch_size: usize,
    /// Maximum permitted scratch size in bytes.
    max_scratch_size: usize,
}

impl HostContext {
    /// Creates a new host context with the specified scratch memory capacity limit.
    #[must_use]
    pub fn new(max_scratch_bytes: usize) -> Self {
        Self {
            scratch: HashMap::new(),
            scratch_size: 0,
            max_scratch_size: max_scratch_bytes,
        }
    }

    /// Retrieves a value from the plugin's private scratch storage.
    #[must_use]
    pub fn get_scratch(&self, key: &str) -> Option<&[u8]> {
        self.scratch.get(key).map(Vec::as_slice)
    }

    /// Stores a key-value pair in scratch storage, checking capacity.
    ///
    /// # Errors
    /// Returns `PluginError::ResourceExceeded` if scratch limit is breached.
    pub fn set_scratch(&mut self, key: String, val: Vec<u8>) -> PluginResult<()> {
        let old_size = self.scratch.get(&key).map_or(0, Vec::len);
        let new_size = val.len();
        let projected = self
            .scratch_size
            .saturating_sub(old_size)
            .saturating_add(new_size);

        if projected > self.max_scratch_size {
            return Err(PluginError::ResourceExceeded(format!(
                "Scratch storage limit exceeded: {} bytes requested, maximum {} bytes",
                projected, self.max_scratch_size
            )));
        }

        self.scratch_size = projected;
        self.scratch.insert(key, val);
        Ok(())
    }

    /// Removes a key from scratch storage.
    pub fn delete_scratch(&mut self, key: &str) -> Option<Vec<u8>> {
        let removed = self.scratch.remove(key);
        if let Some(ref val) = removed {
            self.scratch_size = self.scratch_size.saturating_sub(val.len());
        }
        removed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_host_context_scratch_capacity() {
        let mut ctx = HostContext::new(100); // 100 bytes limit

        assert!(ctx.set_scratch("key1".to_string(), vec![0u8; 50]).is_ok());
        assert_eq!(ctx.get_scratch("key1").unwrap().len(), 50);

        // Within limit
        assert!(ctx.set_scratch("key2".to_string(), vec![1u8; 40]).is_ok());

        // Breaches limit (50 + 40 + 20 = 110 > 100)
        let err = ctx
            .set_scratch("key3".to_string(), vec![2u8; 20])
            .unwrap_err();
        match err {
            PluginError::ResourceExceeded(msg) => {
                assert!(msg.contains("Scratch storage limit exceeded"));
            }
            other => panic!("Expected ResourceExceeded, got {other:?}"),
        }

        // Delete key1 freeing 50 bytes
        assert!(ctx.delete_scratch("key1").is_some());
        // Now key3 succeeds
        assert!(ctx.set_scratch("key3".to_string(), vec![2u8; 20]).is_ok());
    }
}
