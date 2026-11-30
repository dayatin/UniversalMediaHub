//! Universal Media Hub — Sample Metadata Scraper Plugin.
//!
//! Demonstrates how to implement a Wasm metadata scraper using the official `umh-pdk`.

use std::collections::HashMap;
use umh_pdk::{
    export_metadata_scraper, host, MetadataScraperPlugin, ScrapeRequest, ScrapedMetadata,
};

/// Plugin state struct.
#[derive(Default)]
pub struct SampleScraperPlugin;

impl MetadataScraperPlugin for SampleScraperPlugin {
    fn scrape(&mut self, request: ScrapeRequest) -> Result<ScrapedMetadata, String> {
        host::log_info(&format!(
            "Scraping metadata for query='{}', year={:?}",
            request.query, request.year
        ));

        // Check if cached metadata is present in sandboxed scratch storage
        let cache_key = format!("meta:{}", request.query.to_lowercase());
        if let Some(cached_bytes) = host::scratch_get(&cache_key) {
            if let Ok(cached_meta) = serde_json::from_slice::<ScrapedMetadata>(&cached_bytes) {
                host::log_info("Found cached metadata in scratch storage");
                return Ok(cached_meta);
            }
        }

        // Construct normalized metadata response
        let mut external_ids = HashMap::new();
        external_ids.insert("sample_id".to_string(), "s12345".to_string());

        let metadata = ScrapedMetadata {
            title: request.query.clone(),
            original_title: Some(request.query.clone()),
            year: request.year.or(Some(2024)),
            plot: Some(format!("Sample plot description for {}.", request.query)),
            genres: vec!["Drama".to_string(), "Mystery".to_string()],
            poster_url: Some("https://example.com/poster.jpg".to_string()),
            backdrop_url: Some("https://example.com/backdrop.jpg".to_string()),
            rating: Some(8.5),
            runtime_minutes: Some(120),
            cast: vec!["Alice Walker".to_string(), "Bob Stone".to_string()],
            director: Some("Jane Doe".to_string()),
            external_ids,
        };

        // Cache the metadata in scratch storage for future lookups
        if let Ok(serialized) = serde_json::to_vec(&metadata) {
            let _ = host::scratch_set(&cache_key, &serialized);
        }

        Ok(metadata)
    }
}

// Register the plugin entrypoint using PDK macro
export_metadata_scraper!(SampleScraperPlugin);
