//! `umh-api`: HTTP REST API, WebSocket real-time streams, and web asset serving for Universal Media Hub (`FR-HOST-001`, `ADR-001`).

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod assets;
pub mod config;
pub mod middleware;
pub mod router;
pub mod routes;
pub mod server;
pub mod state;
pub mod ws;

pub use assets::{static_asset_handler, WebAssets};

pub use config::{ApiServerConfig, NodeRole};
pub use middleware::error::{ApiError, ApiErrorDetail, ApiErrorResponse};
pub use router::build_router;
pub use routes::health::{HealthStatusResponse, LivenessResponse, ReadinessResponse};
pub use routes::metrics::{generate_prometheus_metrics, PROMETHEUS_CONTENT_TYPE};
pub use routes::system::{PingResponse, SystemCapabilities, SystemInfoResponse};
pub use server::{default_shutdown_signal, ApiServer};
pub use state::AppState;
pub use ws::WsHub;
