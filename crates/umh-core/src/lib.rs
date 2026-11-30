//! `umh-core`: Fundamental domain types, error taxonomy, configuration, and telemetry for Universal Media Hub.
//!
//! Governed by: ADR-001, SYSTEM_CONTEXT_LOGICAL_ARCHITECTURE.md, UMH-ARCH-BASELINE-V1.0

#![forbid(unsafe_code)]
#![warn(missing_docs)]

/// Common UMH system error types and HTTP status mappings.
pub mod error;

/// Common UMH system configuration primitives and defaults.
pub mod config;

/// Structured tracing and zero-PII logging foundation.
pub mod logging;

/// Real-time host and streaming supervisor telemetry primitives.
pub mod telemetry;

/// Diagnostics, self-healing, cluster topology, disaster recovery, and audit query subsystem.
pub mod diagnostics;

/// Localization, internationalization, and translation catalog engine.
pub mod i18n;

pub use config::{AppConfig, ConfigError, NodeRoleConfig};
pub use error::{Result, UMHError};
pub use i18n::{I18nEngine, Locale, PluralForms, TranslationCatalog};
pub use logging::{init_tracing, LoggingConfig};
pub use telemetry::{
    HostSystemMetrics, HostTelemetrySnapshot, NetworkMetrics, ProcessMemoryMetrics,
    StreamingSupervisorMetrics,
};
