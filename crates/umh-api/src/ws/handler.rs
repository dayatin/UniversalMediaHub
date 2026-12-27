//! Axum WebSocket connection upgrade, bidirectional frame pump & subscription handler (`FR-HOST-002`, `ADR-011`).

#![forbid(unsafe_code)]

use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        Query, State,
    },
    response::IntoResponse,
    routing::get,
    Json, Router,
};
use futures_util::{SinkExt, StreamExt};
use serde::Deserialize;
use std::time::{SystemTime, UNIX_EPOCH};
use tracing::{debug, info, warn};
use umh_identity::{AccountRole, SessionClaims};

use crate::{
    middleware::{auth::RequireAdmin, error::ApiErrorResponse},
    state::AppState,
    ws::{
        events::{
            ClientMessage, PlaybackHeartbeatPayload, ServerMessage, SyncEventPayload, WsEvent,
        },
        hub::{WsClientSession, WsConnectionView, WsHub},
    },
};

fn now_epoch_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn now_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

/// Query parameters passed during WebSocket handshake.
#[derive(Debug, Clone, Deserialize, Default)]
pub struct WsHandshakeQueryParams {
    /// Optional bearer access token string passed as query parameter for environments without custom WS headers.
    pub token: Option<String>,
}

/// Constructs the WebSocket API router.
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/ws", get(ws_upgrade_handler))
        .route("/ws/connections", get(list_ws_connections))
}

/// Handles the HTTP GET upgrade handshake to full-duplex WebSocket (`/api/v1/ws`).
pub async fn ws_upgrade_handler(
    State(state): State<AppState>,
    Query(params): Query<WsHandshakeQueryParams>,
    ws: WebSocketUpgrade,
) -> Result<impl IntoResponse, ApiErrorResponse> {
    // Optionally pre-validate token if provided in query params
    let initial_claims = if let Some(ref t) = params.token {
        let claims = state
            .session_token_manager
            .verify_access_token(t)
            .map_err(ApiErrorResponse::from)?;

        let is_rev = state
            .session_token_manager
            .is_revoked(&claims)
            .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;

        if is_rev {
            return Err(ApiErrorResponse::unauthorized(
                "TOKEN_REVOKED",
                "Session or device has been revoked",
            ));
        }

        Some(claims)
    } else {
        None
    };

    Ok(ws.on_upgrade(move |socket| handle_ws_socket(socket, state, initial_claims)))
}

/// Manages full-duplex WebSocket read/write loops, message routing, and topic subscriptions.
async fn handle_ws_socket(
    socket: WebSocket,
    state: AppState,
    initial_claims: Option<SessionClaims>,
) {
    let connection_id = format!("ws_{:016x}", rand::random::<u64>());
    let (mut ws_sender, mut ws_receiver) = socket.split();
    let mut bus_receiver = state.ws_hub.subscribe_events();

    let mut current_claims = initial_claims;
    let mut active_subscribed_topics: Vec<String> = Vec::new();

    // If pre-authenticated via query param, register connection immediately and send confirmation
    if let Some(ref claims) = current_claims {
        let session = WsClientSession {
            connection_id: connection_id.clone(),
            account_id: claims.account_id.clone(),
            profile_id: claims
                .profile_id
                .clone()
                .or_else(|| Some(claims.account_id.clone())),
            device_id: claims.device_id.clone(),
            role: claims.role,
            connected_at_epoch_secs: now_epoch_secs(),
            subscribed_topics: Vec::new(),
        };

        state.ws_hub.register_connection(session).await;

        let auth_msg = ServerMessage::Authenticated {
            account_id: claims.account_id.clone(),
            role: claims.role,
            device_id: claims.device_id.clone(),
        };

        if let Ok(text) = serde_json::to_string(&auth_msg) {
            let _ = ws_sender.send(Message::Text(text.into())).await;
        }

        info!(
            connection_id = %connection_id,
            account_id = %claims.account_id,
            device_id = %claims.device_id,
            role = ?claims.role,
            "WebSocket client connected and authenticated"
        );
    } else {
        debug!(connection_id = %connection_id, "WebSocket client connected (unauthenticated)");
    }

    loop {
        tokio::select! {
            // 1. Inbound messages from WebSocket client
            inbound = ws_receiver.next() => {
                match inbound {
                    Some(Ok(Message::Text(text))) => {
                        let parsed: Result<ClientMessage, _> = serde_json::from_str(&text);
                        match parsed {
                            Ok(ClientMessage::Authenticate { token }) => {
                                match state.session_token_manager.verify_access_token(&token) {
                                    Ok(claims) => {
                                        let is_rev = state.session_token_manager.is_revoked(&claims).unwrap_or(true);
                                        if is_rev {
                                            let err_msg = ServerMessage::Error {
                                                code: "TOKEN_REVOKED".to_string(),
                                                message: "Session or device has been revoked".to_string(),
                                            };
                                            if let Ok(json_str) = serde_json::to_string(&err_msg) {
                                                let _ = ws_sender.send(Message::Text(json_str.into())).await;
                                            }
                                            let _ = ws_sender.send(Message::Close(None)).await;
                                            break;
                                        }

                                        let session = WsClientSession {
                                            connection_id: connection_id.clone(),
                                            account_id: claims.account_id.clone(),
                                            profile_id: claims
                                                .profile_id
                                                .clone()
                                                .or_else(|| Some(claims.account_id.clone())),
                                            device_id: claims.device_id.clone(),
                                            role: claims.role,
                                            connected_at_epoch_secs: now_epoch_secs(),
                                            subscribed_topics: active_subscribed_topics.clone(),
                                        };
                                        state.ws_hub.register_connection(session).await;

                                        let reply = ServerMessage::Authenticated {
                                            account_id: claims.account_id.clone(),
                                            role: claims.role,
                                            device_id: claims.device_id.clone(),
                                        };
                                        current_claims = Some(claims);

                                        if let Ok(json_str) = serde_json::to_string(&reply) {
                                            let _ = ws_sender.send(Message::Text(json_str.into())).await;
                                        }
                                    }
                                    Err(e) => {
                                        let err_msg = ServerMessage::Error {
                                            code: "AUTHENTICATION_FAILED".to_string(),
                                            message: e.to_string(),
                                        };
                                        if let Ok(json_str) = serde_json::to_string(&err_msg) {
                                            let _ = ws_sender.send(Message::Text(json_str.into())).await;
                                        }
                                    }
                                }
                            }
                            Ok(ClientMessage::Ping { nonce }) => {
                                let pong = ServerMessage::Pong {
                                    nonce,
                                    timestamp_ms: now_epoch_ms(),
                                };
                                if let Ok(json_str) = serde_json::to_string(&pong) {
                                    let _ = ws_sender.send(Message::Text(json_str.into())).await;
                                }
                            }
                            Ok(ClientMessage::Subscribe { topics }) => {
                                let Some(ref claims) = current_claims else {
                                    let err_msg = ServerMessage::Error {
                                        code: "AUTHENTICATION_REQUIRED".to_string(),
                                        message: "Must authenticate before subscribing to topic channels".to_string(),
                                    };
                                    if let Ok(json_str) = serde_json::to_string(&err_msg) {
                                        let _ = ws_sender.send(Message::Text(json_str.into())).await;
                                    }
                                    continue;
                                };

                                let mut granted_topics = Vec::new();
                                for topic in topics {
                                    // RBAC check: admin topics require SuperAdmin or HostAdmin
                                    let is_admin_topic = topic.starts_with("admin:") || topic == "admin:transcode" || topic == "system:telemetry";
                                    if is_admin_topic && claims.role != AccountRole::SuperAdmin && claims.role != AccountRole::HostAdmin {
                                        let err_msg = ServerMessage::Error {
                                            code: "INSUFFICIENT_PERMISSIONS".to_string(),
                                            message: format!("Subscribing to admin topic '{topic}' requires administrative role"),
                                        };
                                        if let Ok(json_str) = serde_json::to_string(&err_msg) {
                                            let _ = ws_sender.send(Message::Text(json_str.into())).await;
                                        }
                                        continue;
                                    }

                                    if !active_subscribed_topics.contains(&topic) {
                                        active_subscribed_topics.push(topic.clone());
                                    }
                                    granted_topics.push(topic);
                                }

                                state.ws_hub.add_subscriptions(&connection_id, granted_topics.clone()).await;

                                let reply = ServerMessage::Subscribed {
                                    topics: granted_topics,
                                };
                                if let Ok(json_str) = serde_json::to_string(&reply) {
                                    let _ = ws_sender.send(Message::Text(json_str.into())).await;
                                }
                            }
                            Ok(ClientMessage::Unsubscribe { topics }) => {
                                active_subscribed_topics.retain(|t| !topics.contains(t));
                                state.ws_hub.remove_subscriptions(&connection_id, &topics).await;

                                let reply = ServerMessage::Unsubscribed {
                                    topics,
                                };
                                if let Ok(json_str) = serde_json::to_string(&reply) {
                                    let _ = ws_sender.send(Message::Text(json_str.into())).await;
                                }
                            }
                            Ok(ClientMessage::PlaybackHeartbeat { session_id, position_secs, duration_secs, is_paused }) => {
                                let Some(ref claims) = current_claims else {
                                    continue;
                                };

                                let state_str = if is_paused {
                                    "Paused"
                                } else if duration_secs > 0.0 && position_secs >= duration_secs * 0.92 {
                                    "Completed"
                                } else {
                                    "InProgress"
                                };

                                // Resolve streaming session metadata when session_id refers to an active session
                                let stream_sess = state
                                    .streaming_sessions
                                    .get_session(&session_id)
                                    .ok()
                                    .flatten();
                                // Resolve streaming session metadata when session_id refers to an active session.
                                // Never persist raw `sess_*` IDs into watch_history/profile_watch_history if a
                                // session has already expired or restarted (prevents ghost cards in Continue Watching).
                                let resolved_media_id = if let Some(ref s) = stream_sess {
                                    s.media_id.clone()
                                } else if session_id.starts_with("sess_") {
                                    session_id.clone()
                                } else {
                                    session_id.clone()
                                };
                                let should_persist_progress =
                                    stream_sess.is_some() || !session_id.starts_with("sess_");
                                if should_persist_progress {
                                    let now_ts = format!("{}", now_epoch_secs());
                                    let profile_id = claims
                                        .profile_id
                                        .as_deref()
                                        .or_else(|| stream_sess.as_ref().map(|s| s.profile_id.as_str()))
                                        .unwrap_or("default");
                                    let wp = state.watch_history.update_progress(
                                        profile_id,
                                        &resolved_media_id,
                                        position_secs as u32,
                                        duration_secs as u32,
                                        Some(&claims.device_id),
                                        None,
                                        None,
                                        false,
                                        &now_ts,
                                    );
                                    state
                                        .persist_watch_progress_for_account(&wp, Some(&claims.account_id))
                                        .await;
                                }

                                // Broadcast playback heartbeat on the bus
                                let event = WsEvent::playback_heartbeat(PlaybackHeartbeatPayload {
                                    session_id: session_id.clone(),
                                    account_id: claims.account_id.clone(),
                                    media_id: resolved_media_id,
                                    position_secs,
                                    duration_secs,
                                    state: state_str.to_string(),
                                });
                                state.ws_hub.publish(event);
                            }
                            Ok(ClientMessage::SyncNotification { root_id, path, change_type, size_bytes, blake3_hex }) => {
                                if current_claims.is_some() {
                                    let event = WsEvent::sync_event(SyncEventPayload {
                                        root_id,
                                        path,
                                        change_type,
                                        size_bytes,
                                        blake3_hex,
                                    });
                                    state.ws_hub.publish(event);
                                }
                            }
                            Err(e) => {
                                let err_msg = ServerMessage::Error {
                                    code: "MALFORMED_MESSAGE".to_string(),
                                    message: format!("Failed to parse client message: {e}"),
                                };
                                if let Ok(json_str) = serde_json::to_string(&err_msg) {
                                    let _ = ws_sender.send(Message::Text(json_str.into())).await;
                                }
                            }
                        }
                    }
                    Some(Ok(Message::Close(_))) => {
                        debug!(connection_id = %connection_id, "WebSocket client issued close frame");
                        break;
                    }
                    Some(Ok(_)) => {
                        // Ignore binary / ping frames (handled by axum)
                    }
                    Some(Err(e)) => {
                        warn!(connection_id = %connection_id, error = %e, "WebSocket transport error");
                        break;
                    }
                    None => {
                        // Stream ended
                        break;
                    }
                }
            }

            // 2. Outbound events from system broadcast bus
            event_res = bus_receiver.recv() => {
                match event_res {
                    Ok(event) => {
                        // Check if client is subscribed to this event topic and authorized for its scope
                        let is_subscribed = active_subscribed_topics
                            .iter()
                            .any(|pattern| WsHub::topic_matches(pattern, &event.topic));

                        if is_subscribed
                            && WsHub::can_receive_event(current_claims.as_ref(), &event)
                        {
                            // Check if this connection's device or session was revoked
                            if let Some(ref claims) = current_claims {
                                if let Ok(true) = state.session_token_manager.is_revoked(claims) {
                                    let err_msg = ServerMessage::Error {
                                        code: "TOKEN_REVOKED".to_string(),
                                        message: "Session or device has been revoked".to_string(),
                                    };
                                    if let Ok(json_str) = serde_json::to_string(&err_msg) {
                                        let _ = ws_sender.send(Message::Text(json_str.into())).await;
                                    }
                                    let _ = ws_sender.send(Message::Close(None)).await;
                                    break;
                                }
                            }

                            let msg = ServerMessage::Event(event);
                            if let Ok(json_str) = serde_json::to_string(&msg) {
                                if ws_sender.send(Message::Text(json_str.into())).await.is_err() {
                                    break;
                                }
                            }
                        }
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(lagged_count)) => {
                        warn!(
                            connection_id = %connection_id,
                            lagged = lagged_count,
                            "WebSocket receiver lagged behind broadcast bus"
                        );
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => {
                        break;
                    }
                }
            }
        }
    }

    // Cleanup connection upon disconnect
    state.ws_hub.unregister_connection(&connection_id).await;
    debug!(connection_id = %connection_id, "WebSocket connection cleaned up");
}

/// Lists currently active WebSocket connections (`FR-HOST-002`, `FR-HOST-003`).
///
/// Guarded by `RequireAdmin`.
pub async fn list_ws_connections(
    State(state): State<AppState>,
    _admin: RequireAdmin,
) -> Result<Json<Vec<WsConnectionView>>, ApiErrorResponse> {
    let connections = state.ws_hub.list_connections().await;
    Ok(Json(connections))
}
