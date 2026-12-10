//! `umh-sdk`: Official Rust Client SDK for Universal Media Hub.
//!
//! Provides a zero-external-dependency, asynchronous client library for interacting with
//! UMH REST endpoints, health probes, Prometheus metrics, authentication, media catalog,
//! and VFS storage.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod client;
pub mod error;
pub mod models;
pub mod sync_engine;
pub mod transport;

pub use client::UmhClient;
pub use error::{Result, SdkError};
pub use models::*;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_client_url_parsing() {
        let client = UmhClient::new("http://127.0.0.1:8080").unwrap();
        assert_eq!(client.host(), "127.0.0.1");
        assert_eq!(client.port(), 8080);
        assert_eq!(client.path_prefix(), "");

        let client_path = UmhClient::new("http://media.example.com:9000/api/v1").unwrap();
        assert_eq!(client_path.host(), "media.example.com");
        assert_eq!(client_path.port(), 9000);
        assert_eq!(client_path.path_prefix(), "/api/v1");

        let client_default_port = UmhClient::new("localhost").unwrap();
        assert_eq!(client_default_port.host(), "localhost");
        assert_eq!(client_default_port.port(), 80);
    }

    #[test]
    fn test_client_token_management() {
        let client = UmhClient::new("http://127.0.0.1:8080")
            .unwrap()
            .with_token("test_bearer_token");

        assert_eq!(client.current_token().unwrap(), "test_bearer_token");

        client.set_token(Some("rotated_token".to_string()));
        assert_eq!(client.current_token().unwrap(), "rotated_token");

        client.set_token(None);
        assert!(client.current_token().is_none());
    }
}
