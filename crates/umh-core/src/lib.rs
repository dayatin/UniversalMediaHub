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

/// Cross-device BLAKE3 chunk-delta folder synchronization types and planners (`Subphase 5.2.2`).
pub mod sync;

pub use config::{AppConfig, ConfigError, NodeRoleConfig};
pub use error::{Result, UMHError};
pub use i18n::{I18nEngine, Locale, PluralForms, TranslationCatalog};
pub use logging::{
    build_otlp_traces_json, init_tracing, init_tracing_with_otlp, LoggingConfig, OtlpConfig,
    OtlpExportHandle, OtlpSpanRecord, OtlpTraceLayer,
};
pub use telemetry::{
    HostSystemMetrics, HostTelemetrySnapshot, NetworkMetrics, ProcessMemoryMetrics,
    StreamingSupervisorMetrics,
};
