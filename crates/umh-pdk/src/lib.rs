//! Universal Media Hub (UMH) — Official WebAssembly Plugin Development Kit (PDK).
//!
//! Provides traits, data structures, safe host function bindings, and export macros
//! to build sandboxed WebAssembly plugins for UMH.

pub mod host;
pub mod macros;
pub mod traits;
pub mod types;

pub use host::*;
pub use traits::*;
pub use types::*;

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct DummyScraper;

    impl MetadataScraperPlugin for DummyScraper {
        fn scrape(&mut self, request: ScrapeRequest) -> Result<ScrapedMetadata, String> {
            Ok(ScrapedMetadata {
                title: format!("Enriched {}", request.query),
                year: request.year.or(Some(2025)),
                plot: Some("A gripping story of testing plugins.".to_string()),
                genres: vec!["Sci-Fi".to_string(), "Action".to_string()],
                rating: Some(9.2),
                ..Default::default()
            })
        }
    }

    #[derive(Default)]
    struct DummySink;

    impl NotificationSinkPlugin for DummySink {
        fn handle_notification(&mut self, event: NotificationEvent) -> Result<(), String> {
            if event.title.is_empty() {
                Err("Empty title".to_string())
            } else {
                Ok(())
            }
        }
    }

    #[test]
    fn test_scrape_roundtrip() {
        let req = ScrapeRequest {
            query: "The Matrix".to_string(),
            year: Some(1999),
            media_type: ScrapeMediaType::Movie,
            external_ids: std::collections::HashMap::new(),
        };

        let mut scraper = DummyScraper;
        let res = scraper.scrape(req).expect("Scraper succeeded");
        assert_eq!(res.title, "Enriched The Matrix");
        assert_eq!(res.year, Some(1999));
        assert_eq!(res.rating, Some(9.2));
    }

    #[test]
    fn test_notification_roundtrip() {
        let event = NotificationEvent {
            event_type: "media.indexed".to_string(),
            title: "New Movie Added".to_string(),
            message: "Inception was added to Library".to_string(),
            timestamp_sec: 1700000000,
            severity: NotificationSeverity::Info,
            details: std::collections::HashMap::new(),
        };

        let mut sink = DummySink;
        assert!(sink.handle_notification(event).is_ok());

        let invalid_event = NotificationEvent {
            event_type: "error".to_string(),
            title: "".to_string(),
            message: "test".to_string(),
            timestamp_sec: 1700000000,
            severity: NotificationSeverity::Critical,
            details: std::collections::HashMap::new(),
        };
        assert!(sink.handle_notification(invalid_event).is_err());
    }

    #[test]
    fn test_scratch_storage_mock() {
        assert!(scratch_set("cache_key", b"cached_value").is_ok());
        let val = scratch_get("cache_key");
        assert_eq!(val, Some(b"cached_value".to_vec()));
        assert_eq!(scratch_get("missing_key"), None);
    }

    #[test]
    fn test_http_request_helpers() {
        let req = PluginHttpRequest::get("https://api.themoviedb.org/3/search/movie");
        assert_eq!(req.method, "GET");
        assert_eq!(req.url, "https://api.themoviedb.org/3/search/movie");

        let post_req = PluginHttpRequest::post_json(
            "https://discord.com/api/webhooks/123",
            &serde_json::json!({"content": "hello"}),
        )
        .expect("Valid JSON post");
        assert_eq!(post_req.method, "POST");
        assert!(post_req.body.is_some());
    }
}
