//! WebAssembly Plugin Development Kit (PDK) data exchange structures.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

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
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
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

impl PluginHttpRequest {
    /// Helper to create a GET request.
    pub fn get(url: impl Into<String>) -> Self {
        Self {
            method: "GET".to_string(),
            url: url.into(),
            headers: HashMap::new(),
            body: None,
            timeout_seconds: Some(15),
        }
    }

    /// Helper to create a POST request with JSON body.
    pub fn post_json<T: Serialize>(url: impl Into<String>, body: &T) -> Result<Self, String> {
        let payload = serde_json::to_vec(body).map_err(|e| e.to_string())?;
        let mut headers = HashMap::new();
        headers.insert("Content-Type".to_string(), "application/json".to_string());
        Ok(Self {
            method: "POST".to_string(),
            url: url.into(),
            headers,
            body: Some(payload),
            timeout_seconds: Some(15),
        })
    }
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

impl PluginHttpResponse {
    /// Helper to parse response body as JSON.
    pub fn json<T: for<'a> Deserialize<'a>>(&self) -> Result<T, String> {
        serde_json::from_slice(&self.body).map_err(|e| e.to_string())
    }

    /// Helper to parse response body as UTF-8 string.
    pub fn text(&self) -> Result<String, String> {
        String::from_utf8(self.body.clone()).map_err(|e| e.to_string())
    }
}

/// Severity classification for host logging.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogLevel {
    /// Informational log entry (level 0).
    Info = 0,
    /// Critical or fatal error (level 1).
    Error = 1,
    /// Warning condition (level 2).
    Warn = 2,
}
