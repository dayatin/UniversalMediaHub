//! High-performance asynchronous WebSocket hub, connection registry, and event bus (`FR-HOST-002`, `ADR-011`, `NFR-RES-001`).

#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::{broadcast, RwLock};
use tracing::debug;
use umh_identity::{AccountRole, SessionClaims};

use crate::ws::events::{WatchProgressDeltaPayload, WsEvent, WsEventPayload};

/// Default bounded buffer capacity for the central event broadcast channel (`NFR-RES-001`).
pub const DEFAULT_WS_BUS_CAPACITY: usize = 512;

/// Represents an active WebSocket client session in the connection registry.
#[derive(Debug, Clone)]
pub struct WsClientSession {
    /// Unique connection identifier.
    pub connection_id: String,
    /// Authenticated account ID.
    pub account_id: String,
    /// Active profile ID for profile-scoped sync isolation.
    pub profile_id: Option<String>,
    /// Authenticated device ID.
    pub device_id: String,
    /// RBAC account role.
    pub role: AccountRole,
    /// Connection establishment timestamp in epoch seconds.
    pub connected_at_epoch_secs: u64,
    /// Topics actively subscribed by this connection.
    pub subscribed_topics: Vec<String>,
}

/// Public view of an active WebSocket connection for administrative inspection.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WsConnectionView {
    /// Connection identifier.
    pub connection_id: String,
    /// Account identifier.
    pub account_id: String,
    /// Active profile identifier if scoped.
    #[serde(default)]
    pub profile_id: Option<String>,
    /// Device identifier.
    pub device_id: String,
    /// User role.
    pub role: AccountRole,
    /// Connection establishment timestamp in seconds.
    pub connected_at_epoch_secs: u64,
    /// Active topic subscriptions count.
    pub subscribed_topics_count: usize,
    /// Active topic subscriptions list.
    pub subscribed_topics: Vec<String>,
}

/// Central thread-safe WebSocket hub and event broadcasting engine.
#[derive(Clone)]
pub struct WsHub {
    bus: broadcast::Sender<WsEvent>,
    connections: Arc<RwLock<HashMap<String, WsClientSession>>>,
}

impl Default for WsHub {
    fn default() -> Self {
        Self::new(DEFAULT_WS_BUS_CAPACITY)
    }
}

impl WsHub {
    /// Creates a new `WsHub` with a specified bounded broadcast queue capacity.
    #[must_use]
    pub fn new(capacity: usize) -> Self {
        let (bus, _) = broadcast::channel(capacity);
        Self {
            bus,
            connections: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    /// Publishes a typed event to all connected subscribers across active topic channels.
    ///
    /// Returns the number of currently active receivers that accepted the event.
    pub fn publish(&self, event: WsEvent) -> usize {
        let topic = event.topic.clone();
        match self.bus.send(event) {
            Ok(count) => {
                debug!(topic = %topic, receivers = count, "Dispatched WebSocket event");
                count
            }
            Err(_) => 0, // No active receivers currently listening
        }
    }

    /// Publishes a per-profile watch progress delta event on `watch_progress:<profile_id>`.
    pub fn publish_watch_progress(
        &self,
        rec: &umh_media::WatchProgress,
        account_id: Option<String>,
        removed: bool,
    ) -> usize {
        let payload = WatchProgressDeltaPayload {
            account_id,
            profile_id: rec.profile_id.clone(),
            media_id: rec.media_id.clone(),
            position_secs: rec.position_secs,
            duration_secs: rec.duration_secs,
            progress_ratio: rec.progress_ratio,
            state: if removed {
                "Unplayed".to_string()
            } else {
                rec.state.as_str().to_string()
            },
            play_count: rec.play_count,
            last_played_at: rec.last_played_at.clone(),
            device_id: rec.device_id.clone(),
            selected_audio_stream: rec.selected_audio_stream,
            selected_subtitle_stream: rec.selected_subtitle_stream,
            subtitle_enabled: rec.subtitle_enabled,
            removed,
        };
        self.publish(WsEvent::watch_progress_delta(payload))
    }

    /// Subscribes to the raw internal broadcast event stream.
    #[must_use]
    pub fn subscribe_events(&self) -> broadcast::Receiver<WsEvent> {
        self.bus.subscribe()
    }

    /// Registers a newly authenticated WebSocket connection in the registry.
    pub async fn register_connection(&self, session: WsClientSession) {
        let conn_id = session.connection_id.clone();
        let mut lock = self.connections.write().await;
        lock.insert(conn_id, session);
    }

    /// Deregisters a disconnecting WebSocket connection.
    pub async fn unregister_connection(&self, connection_id: &str) {
        let mut lock = self.connections.write().await;
        if lock.remove(connection_id).is_some() {
            debug!(connection_id = %connection_id, "Deregistered WebSocket connection");
        }
    }

    /// Adds topic subscriptions for a connection.
    pub async fn add_subscriptions(
        &self,
        connection_id: &str,
        new_topics: Vec<String>,
    ) -> Vec<String> {
        let mut lock = self.connections.write().await;
        if let Some(session) = lock.get_mut(connection_id) {
            for topic in new_topics {
                if !session.subscribed_topics.contains(&topic) {
                    session.subscribed_topics.push(topic);
                }
            }
            session.subscribed_topics.clone()
        } else {
            Vec::new()
        }
    }

    /// Removes topic subscriptions for a connection.
    pub async fn remove_subscriptions(
        &self,
        connection_id: &str,
        topics_to_remove: &[String],
    ) -> Vec<String> {
        let mut lock = self.connections.write().await;
        if let Some(session) = lock.get_mut(connection_id) {
            session
                .subscribed_topics
                .retain(|t| !topics_to_remove.contains(t));
            session.subscribed_topics.clone()
        } else {
            Vec::new()
        }
    }

    /// Returns the current count of active concurrent WebSocket connections.
    pub async fn active_connections_count(&self) -> usize {
        let lock = self.connections.read().await;
        lock.len()
    }

    /// Lists active WebSocket connections for administrator telemetry.
    pub async fn list_connections(&self) -> Vec<WsConnectionView> {
        let lock = self.connections.read().await;
        lock.values()
            .map(|s| WsConnectionView {
                connection_id: s.connection_id.clone(),
                account_id: s.account_id.clone(),
                profile_id: s.profile_id.clone(),
                device_id: s.device_id.clone(),
                role: s.role,
                connected_at_epoch_secs: s.connected_at_epoch_secs,
                subscribed_topics_count: s.subscribed_topics.len(),
                subscribed_topics: s.subscribed_topics.clone(),
            })
            .collect()
    }

    /// Enforces per-profile / per-account authorization before outbound WebSocket delivery.
    #[must_use]
    pub fn can_receive_event(claims: Option<&SessionClaims>, event: &WsEvent) -> bool {
        match &event.payload {
            WsEventPayload::WatchProgressDelta(delta) => {
                let Some(claims) = claims else {
                    return false;
                };
                match claims.profile_id.as_deref() {
                    Some(pid) => delta.profile_id == pid,
                    None => {
                        delta.profile_id == claims.account_id
                            || delta.account_id.as_deref() == Some(claims.account_id.as_str())
                    }
                }
            }
            WsEventPayload::PlaybackHeartbeat(hb) => claims
                .map(|c| c.account_id == hb.account_id)
                .unwrap_or(false),
            _ => true,
        }
    }

    /// Checks if a topic pattern matches an incoming event topic.
    ///
    /// Supports exact matches (`media:scanner`), prefix wildcards (`storage:*`, `system:*`), and global wildcard (`*`).
    #[must_use]
    pub fn topic_matches(pattern: &str, event_topic: &str) -> bool {
        if pattern == "*" || pattern == event_topic {
            return true;
        }

        if let Some(prefix) = pattern.strip_suffix(":*") {
            if let Some(event_prefix) = event_topic.split(':').next() {
                return prefix == event_prefix;
            }
        }

        false
    }
}
