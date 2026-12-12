//! WebSocket real-time telemetry, session heartbeats, and synchronization event hub (`FR-HOST-002`, `ADR-011`).

#![forbid(unsafe_code)]

pub mod events;
pub mod handler;
pub mod hub;

pub use events::{
    CastSessionStatePayload, ClientMessage, PlaybackHeartbeatPayload, RevocationPayload,
    ScannerProgressPayload, ServerMessage, StorageStatusPayload, SyncEventPayload,
    SystemTelemetryPayload, TranscodeProgressPayload, WatchProgressDeltaPayload, WsEvent,
    WsEventPayload,
};
pub use handler::router;
pub use hub::{WsClientSession, WsConnectionView, WsHub, DEFAULT_WS_BUS_CAPACITY};
