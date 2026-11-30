//! Structured Logging and Tracing Foundation for Universal Media Hub.
//!
//! Governed by: NFR-SEC-005, ADR-012, UMH-ARCH-BASELINE-V1.0
//!
//! Provides zero-PII structured tracing subscribers supporting both human-readable
//! terminal output and JSON formats with environment filter controls.

use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt, EnvFilter};

/// Logging configuration options.
#[derive(Debug, Clone)]
pub struct LoggingConfig {
    /// Directive filter string (e.g. "info,umh_host=debug,tower_http=trace").
    pub env_filter: String,
    /// Whether to format log events as structured JSON objects.
    pub json_format: bool,
}

impl Default for LoggingConfig {
    fn default() -> Self {
        Self {
            env_filter: "info,umh=debug".to_string(),
            json_format: false,
        }
    }
}

/// Initializes the global tracing subscriber for the process.
///
/// Can be called safely during server bootstrap. Subsequent calls return an error.
///
/// # Errors
/// Returns an error if a global default subscriber has already been set.
pub fn init_tracing(
    config: &LoggingConfig,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let env_filter =
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(&config.env_filter));

    if config.json_format {
        let fmt_layer = tracing_subscriber::fmt::layer()
            .json()
            .flatten_event(true)
            .with_target(true)
            .with_thread_ids(true);

        tracing_subscriber::registry()
            .with(env_filter)
            .with(fmt_layer)
            .try_init()?;
    } else {
        let fmt_layer = tracing_subscriber::fmt::layer()
            .with_target(true)
            .with_thread_ids(false)
            .compact();

        tracing_subscriber::registry()
            .with(env_filter)
            .with(fmt_layer)
            .try_init()?;
    }

    Ok(())
}

/// Redacts sensitive strings (tokens, keys, passwords) to protect user privacy (`NFR-SEC-005`).
#[must_use]
pub fn sanitize_token(token: &str) -> String {
    if token.len() <= 8 {
        "[REDACTED]".to_string()
    } else {
        format!(
            "{}...[REDACTED]...{}",
            &token[..4],
            &token[token.len() - 4..]
        )
    }
}

/// Redacts email addresses to obscure usernames while retaining domain context (`NFR-SEC-005`).
#[must_use]
pub fn sanitize_email(email: &str) -> String {
    if let Some((user, domain)) = email.split_once('@') {
        if user.is_empty() {
            format!("[REDACTED]@{domain}")
        } else {
            let first_char = user.chars().next().unwrap_or('*');
            format!("{first_char}***@{domain}")
        }
    } else {
        "[REDACTED]".to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_logging_config() {
        let config = LoggingConfig::default();
        assert_eq!(config.env_filter, "info,umh=debug");
        assert!(!config.json_format);
    }

    #[test]
    fn test_zero_pii_sanitization() {
        assert_eq!(sanitize_token("secret"), "[REDACTED]");
        let long_token = "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9";
        let sanitized = sanitize_token(long_token);
        assert!(sanitized.starts_with("eyJh"));
        assert!(sanitized.ends_with("VCJ9"));
        assert!(sanitized.contains("[REDACTED]"));

        assert_eq!(sanitize_email("alice@example.com"), "a***@example.com");
        assert_eq!(sanitize_email("notanemail"), "[REDACTED]");
    }
}
