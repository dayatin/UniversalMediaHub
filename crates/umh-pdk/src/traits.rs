//! Plugin trait interfaces for Universal Media Hub Wasm extensions.

use crate::types::{NotificationEvent, ScrapeRequest, ScrapedMetadata};

/// Trait implemented by metadata scraper plugins.
pub trait MetadataScraperPlugin: Default {
    /// Dispatches a metadata scrape request for a given query and media classification.
    ///
    /// # Arguments
    /// * `request` - Structured search parameters including query, year, and external IDs.
    ///
    /// # Returns
    /// Enriched `ScrapedMetadata` or an error string.
    fn scrape(&mut self, request: ScrapeRequest) -> Result<ScrapedMetadata, String>;
}

/// Trait implemented by notification sink plugins.
pub trait NotificationSinkPlugin: Default {
    /// Receives and formats an event for downstream delivery (e.g. Discord, Webhooks).
    ///
    /// # Arguments
    /// * `event` - Normalized system notification event.
    ///
    /// # Returns
    /// `Ok(())` on successful dispatch, or an error string on delivery failure.
    fn handle_notification(&mut self, event: NotificationEvent) -> Result<(), String>;
}
